//! Binds [`App`] to the page: canvas, input, storage, accessible buttons and the service worker.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::futures::spawn_local;
use wasm_bindgen::prelude::*;
use web_sys::{
  CanvasRenderingContext2d, Document, Event, EventTarget, HtmlButtonElement, HtmlCanvasElement,
  HtmlElement, KeyboardEvent, MediaQueryList, MouseEvent, PointerEvent, RegistrationOptions,
  ResizeObserver, ServiceWorkerContainer, ServiceWorkerRegistration, ServiceWorkerUpdateViaCache,
  VisibilityState, Window,
};

use crate::app::{App, Command, key_command};
use crate::game::Dir;
use crate::layout::Rect;
use crate::meter::Meter;
use crate::playout::playout;
use crate::scene::{Action, Painted, Shape};
use crate::theme::css;

/// The page shares its origin with other games, so the key names this one.
const STORE: &str = "rust-2048";
const FONT: &str = "system-ui, -apple-system, sans-serif";
const ACTIONS: [Action; 4] = [
  Action::Meter,
  Action::KeepGoing,
  Action::NewGame,
  Action::Undo,
];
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
  buttons: [(Action, HtmlButtonElement); 4],
  app: App,
  /// Painting is requested on demand, so an idle game costs no battery.
  frame: Option<Closure<dyn FnMut(f64)>>,
  frame_pending: bool,
  touched: bool,
  update_ready: bool,
}

type Shared = Rc<RefCell<Ui>>;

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
      let style = button.style();
      style.set_property("left", &format!("{}px", control.rect.x))?;
      style.set_property("top", &format!("{}px", control.rect.y))?;
      style.set_property("width", &format!("{}px", control.rect.w))?;
      style.set_property("height", &format!("{}px", control.rect.h))?;
      // Not `disabled`: that would throw the keyboard focus away.
      let disabled = if control.enabled { "false" } else { "true" };
      button.set_attribute("aria-disabled", disabled)?;
      if *action == Action::Meter {
        let shown = if self.app.meter_shown() {
          "true"
        } else {
          "false"
        };
        button.set_attribute("aria-pressed", shown)?;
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

  fn run(&mut self, command: Command) -> Result {
    self.touched = true;
    if self.app.run(command, self.now()) {
      self.save();
      self.status.set_text_content(Some(&self.app.announcement()));
      self.sync()?;
    }
    if command == Command::Press(Action::Meter) {
      self.measure_engine();
      self.sync()?;
    }
    self.request_frame()
  }

  /// Times the rules on this device, once each time the figures are switched on.
  fn measure_engine(&mut self) {
    let start = self.now();
    let Some(meter) = self.app.meter() else {
      return;
    };
    let clock = self.window.performance();
    let now = || clock.as_ref().map_or(f64::MAX, |clock| clock.now());
    let (mut moves, mut seed) = (0, 0);
    while now() - start < ENGINE_MS {
      seed = playout(seed, ENGINE_MOVES);
      moves += ENGINE_MOVES;
    }
    // The checksum is used, so the work cannot be optimised away.
    let measured = (moves > 0 && seed != 0).then(|| f64::from(moves) * 1000.0 / (now() - start));
    *meter = Meter::new(measured);
  }

  /// Storage may be blocked or full; then the game goes on without saving.
  fn save(&self) {
    if let Ok(Some(store)) = self.window.local_storage() {
      let _ = store.set_item(STORE, &self.app.save());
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
    .and_then(|store| store.get_item(STORE).ok().flatten());

  let app = App::new(saved.as_deref(), js_sys::Math::random().to_bits());
  let mut buttons = Vec::new();
  for control in ACTIONS {
    let label = match control {
      Action::Meter => "2048. Performance figures",
      Action::KeepGoing => "Keep going",
      Action::NewGame => "New game",
      Action::Undo => "Undo",
    };
    let button = button(&document, label, "control")?;
    stage.append_child(&button)?;
    buttons.push((control, button));
  }
  let buttons = buttons.try_into().map_err(|_| missing("button"))?;

  let ui: Shared = Rc::new(RefCell::new(Ui {
    status: element(&document, "status")?,
    window: window.clone(),
    document: document.clone(),
    stage: stage.clone(),
    canvas,
    context,
    buttons,
    app,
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
    ui.resize()?;
    ui.paint(ui.now())
  });
  install_worker(&ui)
}
