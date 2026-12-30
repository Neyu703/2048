/** The id of a build: the hash that the bundler puts into the name of its script. */
export const buildOf = (url: string): string => /-([\w-]{8})\.js$/.exec(url)?.[1] ?? 'dev'

export const BUILD = buildOf(import.meta.url)
