//! Binds [`App`] to the page: canvas, input, storage, accessible buttons and the service worker.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::futures::spawn_local;
use wasm_bindgen::Clamped;
use wasm_bindgen::prelude::*;
use web_sys::{
  CanvasRenderingContext2d, Document, Event, EventTarget, HtmlButtonElement, HtmlCanvasElement,
  HtmlElement, HtmlInputElement, ImageData, KeyboardEvent, MediaQueryList, MouseEvent,
  PointerEvent, RegistrationOptions, ResizeObserver, ServiceWorkerContainer,
  ServiceWorkerRegistration, ServiceWorkerUpdateViaCache, VisibilityState, Window,
};

use crate::app::{App, Command, key_command};
use crate::game::Dir;
use crate::game::short_seed;
use crate::layout::Rect;
use crate::meter::Meter;
use crate::playout::playout;
use crate::save::decode;
use crate::scene::{Action, HANDLE, Painted, Shape, share_of, side_at, spoken};
use crate::theme::css;

/// The page shares its origin with other games, so the key names this one.
const STORE: &str = "rust-2048";
/// Beside the other versions the game has a save of its own.
const COMPARED: &str = "rust-2048-compare";
const FONT: &str = "system-ui, -apple-system, sans-serif";
/// A save this version cannot read is put aside here before anything overwrites it.
const UNREADABLE: &str = "rust-2048-unreadable";
/// In tab order. The buttons of the dialog follow those of the game.
const ACTIONS: [Action; 12] = [
  Action::Meter,
  Action::KeepGoing,
  Action::NewGame,
  Action::Undo,
  Action::Turbo,
  Action::Auto,
  Action::Setup,
  Action::Smaller,
  Action::Larger,
  Action::SameSeed,
  Action::Start,
  Action::Cancel,
];
/// While the solver plays, saving and describing every move would only cost time.
const AUTO_SAVE_MS: f64 = 1000.0;
/// The slider moves in this many steps, spread by `side_at`.
const SLIDER_STEPS: f64 = 1000.0;
/// Pause between the solver's moves for people who asked for less motion.
const CALM_MS: f64 = 250.0;
/// How long the solver thinks between two frames in turbo mode: two frames of most displays, less
/// what drawing needs.
const TURBO_MS: f64 = 30.0;
/// Long enough for a clock that some browsers round to a millisecond.
const ENGINE_MS: f64 = 40.0;
const ENGINE_MOVES: u32 = 5000;
/// Swipes do not reach the page while VoiceOver is on, so it gets buttons instead.
const DIRECTIONS: [(&str, Dir); 4] = [
  ("Move up", Dir::Up),
  ("Move down", Dir::Down),
  ("Move left", Dir::Left),
  ("Move right", Dir::Right),
];

type Result<T = ()> = std::result::Result<T, JsValue>;

struct Ui {
  window: Window,
  document: Document,
  stage: HtmlElement,
  canvas: HtmlCanvasElement,
  context: CanvasRenderingContext2d,
  status: HtmlElement,
  buttons: Vec<(Action, HtmlButtonElement)>,
  /// The dialog's slider and seed field.
  size: HtmlInputElement,
  seed: HtmlInputElement,
  app: App,
  /// When the solver last moved and its game was last saved.
  solved: f64,
  saved: f64,
  save_every: f64,
  /// Painting is requested on demand, so an idle game costs no battery.
  frame: Option<Closure<dyn FnMut(f64)>>,
  frame_pending: bool,
  touched: bool,
  update_ready: bool,
}

type Shared = Rc<RefCell<Ui>>;

/// Where the game is saved.
fn store_key(window: &Window) -> &'static str {
  match window.location().search() {
    Ok(search) if search.starts_with("?compare") => COMPARED,
    _ => STORE,
  }
}

fn missing(what: &str) -> JsValue {
  JsValue::from_str(&format!("{what} is missing"))
}

fn element<T: JsCast>(document: &Document, id: &str) -> Result<T> {
  document
    .get_element_by_id(id)
    .and_then(|found| found.dyn_into().ok())
    .ok_or_else(|| missing(id))
}

/// Adds a listener that lives as long as the page.
fn listen<E: JsCast + 'static>(
  target: &EventTarget,
  name: &str,
  mut handler: impl FnMut(E) + 'static,
) -> Result {
  let closure =
    Closure::<dyn FnMut(Event)>::new(move |event: Event| handler(event.unchecked_into()));
  target.add_event_listener_with_callback(name, closure.as_ref().unchecked_ref())?;
  closure.forget();
  Ok(())
}

fn button(document: &Document, label: &str, class: &str) -> Result<HtmlButtonElement> {
  let button: HtmlButtonElement = document.create_element("button")?.unchecked_into();
  button.set_type("button");
  button.set_class_name(class);
  button.set_text_content(Some(label));
  Ok(button)
}

const fn flag(value: bool) -> &'static str {
  if value { "true" } else { "false" }
}

/// Lays an element of the page over its painted counterpart.
fn place(element: &HtmlElement, rect: Rect) -> Result {
  let style = element.style();
  style.set_property("left", &format!("{}px", rect.x))?;
  style.set_property("top", &format!("{}px", rect.y))?;
  style.set_property("width", &format!("{}px", rect.w))?;
  style.set_property("height", &format!("{}px", rect.h))
}

thread_local! {
  /// Holds a huge board at one pixel per cell before it is stretched.
  static SMALL: RefCell<Option<CanvasRenderingContext2d>> = const { RefCell::new(None) };
}

fn small(side: u32) -> Result<CanvasRenderingContext2d> {
  SMALL.with_borrow_mut(|kept| {
    let context = match kept.take() {
      Some(context) => context,
      None => {
        let document = web_sys::window().and_then(|window| window.document());
        let document = document.ok_or_else(|| missing("document"))?;
        let canvas: HtmlCanvasElement = document.create_element("canvas")?.unchecked_into();
        let context = canvas.get_context("2d")?;
        context
          .ok_or_else(|| missing("canvas context"))?
          .unchecked_into()
      }
    };
    if let Some(canvas) = context.canvas()
      && canvas.width() != side
    {
      canvas.set_width(side);
      canvas.set_height(side);
    }
    Ok(kept.insert(context).clone())
  })
}

fn paint(context: &CanvasRenderingContext2d, painted: &Painted) -> Result {
  let round = |rect: Rect, radius: f64| {
    context.begin_path();
    context.round_rect_with_f64(rect.x, rect.y, rect.w, rect.h, radius)
  };
  context.set_global_alpha(painted.alpha);
  match &painted.shape {
    Shape::Rect { rect, radius, fill } => {
      round(*rect, *radius)?;
      context.set_fill_style_str(&css(*fill));
      context.fill();
    }
    Shape::Squares { squares, fill } => {
      context.set_fill_style_str(&css(*fill));
      for square in squares {
        context.fill_rect(square.x, square.y, square.w, square.h);
      }
    }
    Shape::Pixels { rect, side, rgba } => {
      let image = ImageData::new_with_u8_clamped_array(Clamped(rgba), *side as u32)?;
      let small = small(*side as u32)?;
      small.put_image_data(&image, 0.0, 0.0)?;
      let source = small.canvas().ok_or_else(|| missing("canvas"))?;
      context.set_image_smoothing_enabled(false);
      let Rect { x, y, w, h } = *rect;
      context.draw_image_with_html_canvas_element_and_dw_and_dh(&source, x, y, w, h)?;
    }
    Shape::Border {
      rect,
      radius,
      width,
      ink,
    } => {
      // The line stays inside the rectangle.
      let inset = Rect::new(
        rect.x + width / 2.0,
        rect.y + width / 2.0,
        (rect.w - width).max(0.0),
        (rect.h - width).max(0.0),
      );
      round(inset, (radius - width / 2.0).max(0.0))?;
      context.set_line_width(*width);
      context.set_stroke_style_str(&css(*ink));
      context.stroke();
    }
    Shape::Strokes { lines, width, ink } => {
      context.begin_path();
      for line in lines {
        for (i, &(x, y)) in line.iter().enumerate() {
          if i == 0 {
            context.move_to(x, y);
          } else {
            context.line_to(x, y);
          }
        }
      }
      context.set_line_width(*width);
      context.set_stroke_style_str(&css(*ink));
      context.stroke();
    }
    Shape::Text {
      text,
      at,
      size,
      weight,
      ink,
    } => {
      context.set_font(&format!("{weight} {size}px {FONT}"));
      context.set_fill_style_str(&css(*ink));
      // Half the height of a capital letter centres the line optically.
      context.fill_text(text, at.0, at.1 + size * 0.36)?;
    }
  }
  Ok(())
}

impl Ui {
  fn now(&self) -> f64 {
    self.window.performance().map_or(0.0, |clock| clock.now())
  }

  fn action_of(&self, event: &Event) -> Option<Action> {
    let target: JsValue = event.target()?.into();
    self
      .buttons
      .iter()
      .find(|(_, button)| AsRef::<JsValue>::as_ref(button) == &target)
      .map(|(action, _)| *action)
  }

  /// Matches the canvas to the page; the backing store follows the pixel density.
  fn resize(&mut self) -> Result {
    let (width, height) = (
      f64::from(self.stage.client_width()),
      f64::from(self.stage.client_height()),
    );
    let density = self.window.device_pixel_ratio().clamp(1.0, 3.0);
    self.canvas.set_width((width * density).round() as u32);
    self.canvas.set_height((height * density).round() as u32);
    // Setting the size resets the context.
    self.context.scale(density, density)?;
    self.context.set_line_cap("round");
    self.context.set_line_join("round");
    self.context.set_text_align("center");
    self.app.resize(width, height);
    self.sync()
  }

  /// Brings the page's buttons and texts in line with the game.
  fn sync(&self) -> Result {
    let controls = self.app.controls();
    for (action, button) in &self.buttons {
      let control = controls.iter().find(|control| control.action == *action);
      button.set_hidden(control.is_none());
      let Some(control) = control else { continue };
      place(button, control.rect)?;
      // Not `disabled`: that would throw the keyboard focus away.
      button.set_attribute("aria-disabled", flag(!control.enabled))?;
      match action {
        Action::Meter => button.set_attribute("aria-pressed", flag(self.app.meter_shown()))?,
        Action::Auto => button.set_attribute("aria-pressed", flag(self.app.auto()))?,
        Action::Turbo => button.set_attribute("aria-pressed", flag(self.app.turbo()))?,
        _ => {}
      }
    }
    let setup = self.app.setup();
    self.size.set_hidden(setup.is_none());
    self.seed.set_hidden(setup.is_none());
    if let Some(setup) = setup {
      let layout = &self.app.layout().setup;
      place(&self.size, layout.slider)?;
      place(&self.seed, layout.seed)?;
      let step = share_of(setup.side) * SLIDER_STEPS;
      self.size.set_value(&step.round().to_string());
      let spoken = format!("{0} by {0}", setup.side);
      self.size.set_attribute("aria-valuetext", &spoken)?;
      if self.seed.value() != setup.seed {
        self.seed.set_value(&setup.seed);
      }
    }
    self
      .canvas
      .set_attribute("aria-label", &self.app.description())
  }

  fn paint(&self, now: f64) -> Result {
    self.context.set_global_alpha(1.0);
    let (width, height) = (self.canvas.width(), self.canvas.height());
    self
      .context
      .clear_rect(0.0, 0.0, f64::from(width), f64::from(height));
    self
      .app
      .scene(now)
      .iter()
      .try_for_each(|painted| paint(&self.context, painted))
  }

  fn request_frame(&mut self) -> Result {
    if self.frame_pending {
      return Ok(());
    }
    if let Some(frame) = &self.frame {
      self
        .window
        .request_animation_frame(frame.as_ref().unchecked_ref())?;
      self.frame_pending = true;
    }
    Ok(())
  }

  /// Draws one frame; `vsync` is when the browser started it.
  fn on_frame(&mut self, vsync: f64) -> Result {
    self.frame_pending = false;
    self.solve(vsync)?;
    let now = self.now();
    self.paint(now)?;
    let draw = self.now() - now;
    if let Some(meter) = self.app.meter() {
      meter.frame(vsync, draw);
    }
    if self.app.animating(now) {
      self.request_frame()?;
    }
    Ok(())
  }

  /// Lets the solver make its move for this frame, or as many as it can in turbo mode.
  fn solve(&mut self, vsync: f64) -> Result {
    let calm = self.app.reduced_motion() && !self.app.turbo() && vsync - self.solved < CALM_MS;
    if !self.app.auto() || calm {
      return Ok(());
    }
    self.solved = vsync;
    let start = self.now();
    let mut goes_on = self.app.auto_step(start);
    let mut moves = 1;
    while goes_on && self.app.turbo() && self.now() - start < TURBO_MS {
      goes_on = self.app.auto_step(start);
      moves += 1;
    }
    let end = self.now();
    self.app.note_thinking(moves, end - start, end);
    if !goes_on || end - self.saved >= self.save_every {
      let before = self.now();
      self.changed()?;
      self.saved = self.now();
      // Saving a huge board takes long, so it then happens less often.
      self.save_every = AUTO_SAVE_MS.max(50.0 * (self.saved - before));
    }
    Ok(())
  }

  /// Saves the game and tells the page about it.
  fn changed(&self) -> Result {
    self.save();
    if !self.app.auto() {
      self.status.set_text_content(Some(&self.app.announcement()));
    }
    self.sync()
  }

  fn run(&mut self, command: Command) -> Result {
    self.touched = true;
    let dialog = self.app.setup().is_some();
    let changed = self.app.run(command, self.now());
    if command == Command::Press(Action::Meter) {
      self.measure_engine();
    }
    if changed {
      self.changed()?;
    } else {
      self.sync()?;
    }
    // The focused button may just have disappeared, so the dialog takes and returns the focus.
    match (dialog, self.app.setup().is_some()) {
      (false, true) => self.size.focus()?,
      (true, false) => self.focus(Action::Setup)?,
      _ => {}
    }
    self.request_frame()
  }

  fn focus(&self, action: Action) -> Result {
    let button = self.buttons.iter().find(|(other, _)| *other == action);
    button.map_or(Ok(()), |(_, button)| button.focus())
  }

  /// Times the rules on this device, once each time the figures are switched on.
  fn measure_engine(&mut self) {
    let start = self.now();
    let Some(meter) = self.app.meter() else {
      return;
    };
    let clock = self.window.performance();
    let now = || clock.as_ref().map_or(f64::MAX, |clock| clock.now());
    let (mut moves, mut checksum) = (0, 0);
    while now() - start < ENGINE_MS {
      checksum ^= playout(moves, ENGINE_MOVES);
      moves += ENGINE_MOVES;
    }
    // The checksum is used, so the work cannot be optimised away.
    let measured = (checksum != 0).then(|| f64::from(moves) * 1000.0 / (now() - start));
    *meter = Meter::new(measured, None);
  }

  /// Storage may be blocked or full; then the game goes on without saving.
  fn save(&self) {
    if let Ok(Some(store)) = self.window.local_storage() {
      let _ = store.set_item(store_key(&self.window), &self.app.save());
    }
  }

  fn hidden(&self) -> bool {
    self.document.visibility_state() == VisibilityState::Hidden
  }

  /// Switches to a new version while nobody is looking or before the first move.
  fn update_if_idle(&self) -> Result {
    if self.update_ready && (self.hidden() || !self.touched) {
      self.window.location().reload()?;
    }
    Ok(())
  }
}

/// Runs `work` on the shared state; errors go to the console instead of stopping the game.
fn with(ui: &Shared, work: impl FnOnce(&mut Ui) -> Result) {
  if let Ok(mut ui) = ui.try_borrow_mut()
    && let Err(error) = work(&mut ui)
  {
    js_sys::Reflect::get(&js_sys::global(), &"reportError".into())
      .and_then(|report| report.dyn_into::<js_sys::Function>())
      .and_then(|report| report.call1(&JsValue::UNDEFINED, &error))
      .ok();
  }
}

fn listen_to_input(ui: &Shared) -> Result {
  let (window, stage) = {
    let ui = ui.borrow();
    (ui.window.clone(), ui.stage.clone())
  };

  let shared = ui.clone();
  listen(&window, "keydown", move |event: KeyboardEvent| {
    let input = event
      .target()
      .and_then(|target| target.dyn_into::<HtmlInputElement>().ok());
    if let Some(input) = input {
      let on_slider = input.type_() == "range";
      // The slider and the seed field need every other key themselves.
      let action = match event.key().as_str() {
        "Enter" => Action::Start,
        "Escape" => Action::Cancel,
        "ArrowLeft" | "ArrowDown" if on_slider => Action::Smaller,
        "ArrowRight" | "ArrowUp" if on_slider => Action::Larger,
        _ => return,
      };
      event.prevent_default();
      with(&shared, |ui| ui.run(Command::Press(action)));
      return;
    }
    if event.alt_key() || event.ctrl_key() || event.meta_key() {
      return;
    }
    let Some(command) = key_command(&event.key()) else {
      return;
    };
    event.prevent_default();
    if event.repeat() && matches!(command, Command::Press(_)) {
      return;
    }
    with(&shared, |ui| ui.run(command));
  })?;

  let shared = ui.clone();
  listen(&stage, "pointerdown", move |event: PointerEvent| {
    if !event.is_primary() || event.button() != 0 {
      return;
    }
    with(&shared, |ui| {
      let on = ui.action_of(&event);
      ui.app
        .pointer_down(event.client_x().into(), event.client_y().into(), on);
      ui.request_frame()
    });
  })?;

  // On the window, so a mouse may leave the board during a swipe.
  let shared = ui.clone();
  listen(&window, "pointermove", move |event: PointerEvent| {
    if !event.is_primary() {
      return;
    }
    with(&shared, |ui| {
      let command = ui
        .app
        .pointer_move(event.client_x().into(), event.client_y().into());
      command.map_or(Ok(()), |command| ui.run(command))
    });
  })?;

  for name in ["pointerup", "pointercancel"] {
    let shared = ui.clone();
    listen(&window, name, move |event: PointerEvent| {
      if !event.is_primary() {
        return;
      }
      with(&shared, |ui| {
        ui.app.pointer_up();
        ui.request_frame()
      });
    })?;
  }

  for name in ["pointerover", "pointerout"] {
    let shared = ui.clone();
    listen(&stage, name, move |event: PointerEvent| {
      if event.pointer_type() != "mouse" {
        return;
      }
      with(&shared, |ui| {
        let over = event.type_() == "pointerover";
        ui.app.hover(ui.action_of(&event).filter(|_| over));
        ui.request_frame()
      });
    })?;
  }

  let (size, seed) = {
    let ui = ui.borrow();
    (ui.size.clone(), ui.seed.clone())
  };
  let shared = ui.clone();
  listen(&size, "input", move |_: Event| {
    with(&shared, |ui| {
      if let Ok(step) = ui.size.value().parse::<f64>() {
        ui.app.set_side(side_at(step / SLIDER_STEPS));
      }
      ui.sync()?;
      ui.request_frame()
    });
  })?;
  let shared = ui.clone();
  listen(&seed, "input", move |_: Event| {
    with(&shared, |ui| {
      ui.app.set_seed(&ui.seed.value());
      ui.sync()
    });
  })?;

  let shared = ui.clone();
  listen(&stage, "click", move |event: MouseEvent| {
    with(&shared, |ui| {
      let Some(action) = ui.action_of(&event) else {
        return Ok(());
      };
      // Keyboard clicks have a detail of 0.
      let command = ui.app.click(action, event.detail() != 0);
      command.map_or(Ok(()), |command| ui.run(command))
    });
  })
}

fn listen_to_page(ui: &Shared) -> Result {
  let (window, document, stage) = {
    let ui = ui.borrow();
    (ui.window.clone(), ui.document.clone(), ui.stage.clone())
  };

  let shared = ui.clone();
  let resized = Closure::<dyn FnMut()>::new(move || {
    with(&shared, |ui| {
      ui.resize()?;
      // At once, because resizing has just cleared the canvas.
      ui.paint(ui.now())
    });
  });
  ResizeObserver::new(resized.as_ref().unchecked_ref())?.observe(&stage);
  resized.forget();

  if let Some(query) = window.match_media("(prefers-reduced-motion: reduce)")? {
    ui.borrow_mut().app.set_reduced_motion(query.matches());
    let shared = ui.clone();
    let source: MediaQueryList = query.clone();
    listen(&query, "change", move |_: Event| {
      with(&shared, |ui| {
        ui.app.set_reduced_motion(source.matches());
        Ok(())
      });
    })?;
  }

  // iOS may drop the canvas content of an app in the background, so it is painted again.
  let shared = ui.clone();
  listen(&document, "visibilitychange", move |_: Event| {
    with(&shared, |ui| {
      if ui.app.auto() {
        ui.save();
      }
      ui.update_if_idle()?;
      ui.frame_pending = false;
      if let Some(meter) = ui.app.meter() {
        meter.reset();
      }
      ui.request_frame()
    });
  })?;
  let shared = ui.clone();
  listen(&window, "pageshow", move |_: Event| {
    with(&shared, Ui::request_frame);
  })
}

/// Makes the game work offline and picks up new versions. Browsers without support just skip it.
fn install_worker(ui: &Shared) -> Result {
  let (window, document) = {
    let ui = ui.borrow();
    (ui.window.clone(), ui.document.clone())
  };
  let navigator = window.navigator();
  if !js_sys::Reflect::has(&navigator, &"serviceWorker".into())? {
    return Ok(());
  }
  let container: ServiceWorkerContainer = navigator.service_worker();
  // The first worker of a new visitor is not an update.
  if container.controller().is_some() {
    let shared = ui.clone();
    listen(&container, "controllerchange", move |_: Event| {
      with(&shared, |ui| {
        ui.update_ready = true;
        ui.update_if_idle()
      });
    })?;
  }
  let options = RegistrationOptions::new();
  options.set_update_via_cache(ServiceWorkerUpdateViaCache::None);
  // Being offline is normal here, so failed requests are no error.
  spawn_local(async move {
    let Ok(registration) = container.register_with_options("sw.js", &options).await else {
      return;
    };
    let registration: ServiceWorkerRegistration = registration.unchecked_into();
    // Registering a known worker does not look for a new one by itself.
    look_for_update(&registration);
    // A home screen app may stay open for days, so it asks again whenever it comes back.
    let page = document.clone();
    let _ = listen(&page, "visibilitychange", move |_: Event| {
      if document.visibility_state() == VisibilityState::Visible {
        look_for_update(&registration);
      }
    });
  });
  Ok(())
}

fn look_for_update(registration: &ServiceWorkerRegistration) {
  if let Ok(update) = registration.update() {
    spawn_local(async move {
      let _ = update.await;
    });
  }
}

/// Asks the browser not to evict the save; a refusal changes nothing.
fn keep_storage(window: &Window) {
  let navigator = window.navigator();
  if js_sys::Reflect::has(&navigator, &"storage".into()).unwrap_or(false)
    && let Ok(request) = navigator.storage().persist()
  {
    spawn_local(async move {
      let _ = request.await;
    });
  }
}

#[wasm_bindgen(start)]
fn main() -> Result {
  let window = web_sys::window().ok_or_else(|| missing("window"))?;
  let document = window.document().ok_or_else(|| missing("document"))?;
  let stage: HtmlElement = element(&document, "stage")?;
  let canvas: HtmlCanvasElement = element(&document, "canvas")?;
  let context: CanvasRenderingContext2d = canvas
    .get_context("2d")?
    .ok_or_else(|| missing("canvas context"))?
    .unchecked_into();
  let saved = window
    .local_storage()
    .ok()
    .flatten()
    .and_then(|store| store.get_item(store_key(&window)).ok().flatten());

  if let Some(saved) = saved.as_deref().filter(|saved| decode(saved).is_none())
    && let Ok(Some(store)) = window.local_storage()
  {
    let _ = store.set_item(UNREADABLE, saved);
  }
  keep_storage(&window);

  let seed = short_seed(js_sys::Math::random().to_bits());
  let mut app = App::new(saved.as_deref(), seed);
  let build = document
    .query_selector("meta[name=build]")?
    .and_then(|meta| meta.get_attribute("content"));
  app.set_build(build.unwrap_or_default());
  let mut buttons = Vec::new();
  for control in ACTIONS {
    let button = button(&document, spoken(control), "control")?;
    stage.append_child(&button)?;
    buttons.push((control, button));
  }
  let size: HtmlInputElement = element(&document, "size")?;
  size.set_min("0");
  size.set_max(&SLIDER_STEPS.to_string());
  size
    .style()
    .set_property("--handle", &format!("{HANDLE}px"))?;

  let ui: Shared = Rc::new(RefCell::new(Ui {
    status: element(&document, "status")?,
    window: window.clone(),
    document: document.clone(),
    stage: stage.clone(),
    canvas,
    context,
    buttons,
    size,
    seed: element(&document, "seed")?,
    app,
    solved: 0.0,
    saved: 0.0,
    save_every: AUTO_SAVE_MS,
    frame: None,
    frame_pending: false,
    touched: false,
    update_ready: false,
  }));

  let shared = ui.clone();
  ui.borrow_mut().frame = Some(Closure::new(move |vsync| {
    with(&shared, |ui| ui.on_frame(vsync));
  }));

  for (label, dir) in DIRECTIONS {
    let button = button(&document, label, "spoken")?;
    button.set_tab_index(-1);
    let shared = ui.clone();
    listen(&button, "click", move |_: Event| {
      with(&shared, |ui| ui.run(Command::Move(dir)));
    })?;
    stage.append_child(&button)?;
  }

  listen_to_input(&ui)?;
  listen_to_page(&ui)?;
  with(&ui, |ui| {
    ui.measure_engine();
    ui.resize()?;
    ui.request_frame()?;
    ui.paint(ui.now())
  });
  install_worker(&ui)
}
