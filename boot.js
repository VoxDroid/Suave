// Before the first paint: the chosen wallpaper, dark or light, and the material, so that nothing flashes.
'use strict';
(function () {
  const root = document.documentElement;
  let kept = {};
  try { kept = JSON.parse(localStorage.getItem('suave-page')) || {}; } catch (e) { kept = {}; }
  const walls = ['dusk', 'tide', 'moss', 'iris'];
  const mode = ['dark', 'light'].includes(kept.mode) ? kept.mode : (matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark');
  root.dataset.wall = walls.includes(kept.wall) ? kept.wall : 'dusk';
  root.dataset.mode = mode;
  root.dataset.material = kept.material === 'glass' ? 'glass' : 'solid';
  root.classList.add('js');
  // If the rest does not arrive, the plain page has to do.
  window.addEventListener('load', () => { if (!window.suaveUp) root.classList.remove('js'); });
})();
