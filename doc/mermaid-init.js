// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Written by `mdbook-mermaid install doc` (0.17.1), then changed: Mermaid comes from a CDN instead
// of a 2.6 MB copy in the repository; diagrams are drawn at their natural size (`useMaxWidth`), so
// `mermaid.css` can let them widen past the text column, with less space around their boxes; and
// their colors and font are the current mdBook theme's. See doc/dev/docs.md.

(async () => {
    const themes = ['light', 'rust', 'coal', 'navy', 'ayu'];
    const html = document.documentElement;
    const current = themes.find((theme) => html.classList.contains(theme));

    // The mdBook theme's colors, from its CSS variables.
    const style = getComputedStyle(html);
    const color = (name) => style.getPropertyValue(name).trim();
    const fg = color('--fg');
    const bg = color('--bg');
    const themeVariables = {
        background: bg,
        fontFamily: getComputedStyle(document.body).fontFamily,
        fontSize: '15px',
        // Boxes: the page's background, framed in the links' color.
        primaryColor: bg,
        primaryTextColor: fg,
        primaryBorderColor: color('--links'),
        // Groups: tinted like the tables' alternate rows, bordered like their header.
        clusterBkg: color('--table-alternate-bg'),
        clusterBorder: color('--table-header-bg'),
        titleColor: fg,
        lineColor: fg,
        textColor: fg,
        edgeLabelBackground: bg,
    };

    // The version mdbook-mermaid 0.17.1 bundles.
    const { default: mermaid } = await import(
        'https://cdn.jsdelivr.net/npm/mermaid@11.6.0/dist/mermaid.esm.min.mjs'
    );
    // Tighter than Mermaid's defaults (50 px between boxes and ranks, 15 px inside a box, text
    // wrapped at 200 px), so a diagram wastes less of the page.
    const flowchart = {
        useMaxWidth: false,
        nodeSpacing: 20,
        rankSpacing: 30,
        padding: 6,
        diagramPadding: 4,
        wrappingWidth: 320,
        // Room for a group's title above its boxes, which the smaller padding takes away.
        subGraphTitleMargin: { top: 2, bottom: 10 },
    };
    mermaid.initialize({ startOnLoad: false, theme: 'base', themeVariables, flowchart });
    await mermaid.run({ querySelector: 'pre.mermaid' });

    // The simplest way to draw the diagrams again in another theme's colors is to reload the page.
    for (const theme of themes) {
        document.getElementById('mdbook-theme-' + theme)?.addEventListener('click', () => {
            if (theme !== current) {
                window.location.reload();
            }
        });
    }
})();
