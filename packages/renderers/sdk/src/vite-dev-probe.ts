// The check probe on a renderer development page (see `rendererDevServerPlugin` in vite.ts), and the renderer's start
// after it.

/** The development page's global promise that the check probe has loaded (see `devProbeScript`). */
const devProbeLoaded = 'projectionsDevProbeLoaded'

/**
 * Loads the renderer check probe from a local Inspector (a loopback host
 * origin), as the Inspector injects it into the bundles it serves, so its
 * renderer checks also run against a development server. `devProbeLoaded`
 * settles once the probe has run, or failed to load, or at once without an
 * Inspector.
 */
export const devProbeScript =
  `window.${devProbeLoaded}=new Promise(function(done){try{var o=new URLSearchParams(location.hash.slice(1)).get('origin');` +
  "if(o&&/^http:\\/\\/(localhost|127\\.0\\.0\\.1):\\d+$/.test(o)){var s=document.createElement('script');s.src=o+'/fixtures/probe.js';" +
  's.onload=s.onerror=function(){done()};document.head.appendChild(s);return}}catch(e){}done()})'

/**
 * Starts the renderer at `entry` once the probe has loaded. A bundle's probe is inlined ahead of its renderer, and the
 * Inspector connects to it when the renderer says it's ready: a renderer that started while the probe still loaded
 * could say so first, and the Inspector's connection would go unanswered.
 */
export const devEntryScript = (entry: string) =>
  `await window.${devProbeLoaded};await import(${JSON.stringify(entry).replaceAll('<', '\\u003c')})`
