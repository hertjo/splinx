//! The default SVG filters: the ones Effect › SVG Filters lists in every document. They are
//! Splinx's own set, written with the primitives of Filter Effects Module Level 1 and computed in
//! sRGB (`color-interpolation-filters="sRGB"`), so colours that pass through unchanged stay exactly
//! as drawn. A document may hold a filter of the same name (`svgFilter.define`): it then stands in
//! the default's place in the lists.

/// A default SVG filter: its name (the element's `id`) and the element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefaultFilter {
    pub name: &'static str,
    pub xml: &'static str,
}

const fn f(name: &'static str, xml: &'static str) -> DefaultFilter {
    DefaultFilter { name, xml }
}

/// The default filters, in the order the menu lists them.
pub const DEFAULT_FILTERS: [DefaultFilter; 18] = [
    f(
        "Soft Blur",
        r#"<filter id="Soft Blur" x="-15%" y="-15%" width="130%" height="130%" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="1.5"/></filter>"#,
    ),
    f(
        "Strong Blur",
        r#"<filter id="Strong Blur" x="-40%" y="-40%" width="180%" height="180%" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="5"/></filter>"#,
    ),
    f(
        "Drop Shadow",
        r##"<filter id="Drop Shadow" x="-25%" y="-25%" width="160%" height="160%" color-interpolation-filters="sRGB"><feGaussianBlur in="SourceAlpha" stdDeviation="2.5"/><feOffset dx="3" dy="4" result="offset"/><feFlood flood-color="#1b1f2a" flood-opacity="0.42"/><feComposite in2="offset" operator="in"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>"##,
    ),
    f(
        "Hard Shadow",
        r##"<filter id="Hard Shadow" x="-10%" y="-10%" width="130%" height="130%" color-interpolation-filters="sRGB"><feOffset in="SourceAlpha" dx="4" dy="4" result="offset"/><feFlood flood-color="#1b1f2a" flood-opacity="0.55"/><feComposite in2="offset" operator="in"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>"##,
    ),
    f(
        "Inner Shadow",
        r##"<filter id="Inner Shadow" color-interpolation-filters="sRGB"><feComponentTransfer in="SourceAlpha"><feFuncA type="table" tableValues="1 0"/></feComponentTransfer><feGaussianBlur stdDeviation="2"/><feOffset dx="2" dy="3" result="rim"/><feFlood flood-color="#000000" flood-opacity="0.5"/><feComposite in2="rim" operator="in"/><feComposite in2="SourceAlpha" operator="in" result="shade"/><feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="shade"/></feMerge></filter>"##,
    ),
    f(
        "Glow",
        r##"<filter id="Glow" x="-35%" y="-35%" width="170%" height="170%" color-interpolation-filters="sRGB"><feMorphology in="SourceAlpha" operator="dilate" radius="1"/><feGaussianBlur stdDeviation="3.5" result="halo"/><feFlood flood-color="#ffc247" flood-opacity="0.9"/><feComposite in2="halo" operator="in"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>"##,
    ),
    f(
        "Neon",
        r#"<filter id="Neon" x="-50%" y="-50%" width="200%" height="200%" color-interpolation-filters="sRGB"><feColorMatrix in="SourceGraphic" type="matrix" values="1.856 -0.787 -0.079 0 0.11  -0.309 1.052 -0.105 0 0.462  -0.444 -1.495 1.939 0 1.1  0 0 0 1 0" result="hue"/><feMorphology in="hue" operator="dilate" radius="0.35" result="wide"/><feMorphology in="SourceAlpha" operator="erode" radius="2.4" result="inner"/><feComposite in="wide" in2="inner" operator="out" result="ring"/><feColorMatrix in="ring" type="matrix" values="0.3 0 0 0 0.7  0 0.3 0 0 0.7  0 0 0.3 0 0.7  0 0 0 1 0" result="tube"/><feGaussianBlur in="ring" stdDeviation="2.6" result="soft"/><feComposite in="soft" in2="SourceAlpha" operator="in" result="innerglow"/><feGaussianBlur in="wide" stdDeviation="1.8" result="near0"/><feColorMatrix in="near0" type="matrix" values="1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 1.7 0" result="near"/><feGaussianBlur in="wide" stdDeviation="6" result="far0"/><feColorMatrix in="far0" type="matrix" values="1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 1.4 0" result="far"/><feMerge><feMergeNode in="far"/><feMergeNode in="near"/><feMergeNode in="SourceGraphic"/><feMergeNode in="innerglow"/><feMergeNode in="innerglow"/><feMergeNode in="tube"/></feMerge></filter>"#,
    ),
    f(
        "Outline",
        r##"<filter id="Outline" x="-15%" y="-15%" width="130%" height="130%" color-interpolation-filters="sRGB"><feMorphology in="SourceAlpha" operator="dilate" radius="1.5" result="grown"/><feFlood flood-color="#1b1f2a"/><feComposite in2="grown" operator="in"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>"##,
    ),
    f(
        "Bevel",
        r##"<filter id="Bevel" color-interpolation-filters="sRGB"><feGaussianBlur in="SourceAlpha" stdDeviation="1.6" result="height"/><feSpecularLighting in="height" surfaceScale="3" specularConstant="0.75" specularExponent="18" lighting-color="#ffffff" result="shine"><feDistantLight azimuth="235" elevation="40"/></feSpecularLighting><feComposite in="shine" in2="SourceAlpha" operator="in" result="lit"/><feComposite in="SourceGraphic" in2="lit" operator="arithmetic" k2="1" k3="1"/></filter>"##,
    ),
    f(
        "Emboss",
        r##"<filter id="Emboss" color-interpolation-filters="sRGB"><feGaussianBlur in="SourceAlpha" stdDeviation="1.2"/><feDiffuseLighting surfaceScale="4" diffuseConstant="1" lighting-color="#ffffff"><feDistantLight azimuth="225" elevation="35"/></feDiffuseLighting><feComposite in2="SourceAlpha" operator="in" result="relief"/><feComposite in="SourceGraphic" in2="relief" operator="arithmetic" k1="1.74"/></filter>"##,
    ),
    f(
        "Rough Edges",
        r#"<filter id="Rough Edges" x="-15%" y="-15%" width="130%" height="130%" color-interpolation-filters="sRGB"><feTurbulence type="turbulence" baseFrequency="0.06" numOctaves="2" seed="3" result="noise"/><feDisplacementMap in="SourceGraphic" in2="noise" scale="5" xChannelSelector="R" yChannelSelector="G"/></filter>"#,
    ),
    f(
        "Ripple",
        r#"<filter id="Ripple" x="-10%" y="-10%" width="120%" height="120%" color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency="0.012 0.04" numOctaves="1" seed="7" result="waves"/><feDisplacementMap in="SourceGraphic" in2="waves" scale="9" xChannelSelector="R" yChannelSelector="B"/></filter>"#,
    ),
    f(
        "Grain",
        r#"<filter id="Grain" color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency="0.8" numOctaves="2" seed="11"/><feColorMatrix type="matrix" values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 -1.6 1.05"/><feComposite in2="SourceAlpha" operator="in" result="specks"/><feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="specks"/></feMerge></filter>"#,
    ),
    f("Grayscale", r#"<filter id="Grayscale" color-interpolation-filters="sRGB"><feColorMatrix type="saturate" values="0"/></filter>"#),
    f(
        "Sepia",
        r#"<filter id="Sepia" color-interpolation-filters="sRGB"><feColorMatrix type="matrix" values="0.393 0.769 0.189 0 0  0.349 0.686 0.168 0 0  0.272 0.534 0.131 0 0  0 0 0 1 0"/></filter>"#,
    ),
    f(
        "Posterize",
        r#"<filter id="Posterize" color-interpolation-filters="sRGB"><feComponentTransfer><feFuncR type="discrete" tableValues="0 0.33 0.67 1"/><feFuncG type="discrete" tableValues="0 0.33 0.67 1"/><feFuncB type="discrete" tableValues="0 0.33 0.67 1"/></feComponentTransfer></filter>"#,
    ),
    f(
        "Invert",
        r#"<filter id="Invert" color-interpolation-filters="sRGB"><feComponentTransfer><feFuncR type="table" tableValues="1 0"/><feFuncG type="table" tableValues="1 0"/><feFuncB type="table" tableValues="1 0"/></feComponentTransfer></filter>"#,
    ),
    f("Hue Shift", r#"<filter id="Hue Shift" color-interpolation-filters="sRGB"><feColorMatrix type="hueRotate" values="120"/></filter>"#),
];

/// The default filter named `name`.
pub fn default_filter(name: &str) -> Option<DefaultFilter> {
    DEFAULT_FILTERS.iter().copied().find(|f| f.name == name)
}
