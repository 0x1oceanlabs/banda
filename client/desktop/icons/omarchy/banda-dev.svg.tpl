<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <title>Banda Dev</title>
  <desc>Banda Dev's mark on its own, one tile and two, with a hard shadow. Drawn by Banda's client/desktop/icons/draw.mjs; Banda Dev writes this file again as it starts.</desc>
  <defs>
    <linearGradient id="main" x1="0" y1="0" x2="1" y2="1">
      <stop stop-color="{{ icon_main }}"/>
      <stop offset="1" stop-color="{{ icon_main_end }}"/>
    </linearGradient>
  </defs>
  <g transform="translate(256 256) scale(1.25) translate(-256 -256)">
    <g transform="translate(0 9)">
  <rect x="120" y="112" width="120" height="288" rx="44" fill="{{ icon_shadow }}"/>
  <rect x="276" y="112" width="120" height="120" rx="40" fill="{{ icon_shadow }}" transform="rotate(-8 336 172)"/>
  <rect x="276" y="280" width="120" height="120" rx="40" fill="{{ icon_shadow }}"/>
    </g>
  <rect x="120" y="112" width="120" height="288" rx="44" fill="url(#main)"/>
  <rect x="276" y="112" width="120" height="120" rx="40" fill="url(#main)" transform="rotate(-8 336 172)"/>
  <rect x="276" y="280" width="120" height="120" rx="40" fill="{{ icon_orange }}"/>
  </g>
</svg>
