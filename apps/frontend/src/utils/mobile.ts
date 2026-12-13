/** Design size of the main window. The whole UI is zoomed to fit the real window. */
export const BASE_WIDTH = 1400;
export const BASE_HEIGHT = 820;

/**
 * Scales the whole page with CSS zoom so that shrinking the window or changing
 * its aspect ratio keeps the same layout (nothing wraps, hides or gets cut off).
 * `--vh` is 1% of the window height in zoomed CSS pixels.
 */
export const setupMobileVH = () => {
    const root = document.documentElement;
    const apply = () => {
        const w = window.innerWidth;
        const h = window.innerHeight;
        const z = Math.min(
            1.5,
            Math.max(0.55, Math.min(w / BASE_WIDTH, h / BASE_HEIGHT)),
        );
        root.style.zoom = String(z);
        root.style.setProperty("--ui-zoom", String(z));
        root.style.setProperty("--vh", `${h / z / 100}px`);
        root.style.setProperty("--vw", `${w / z / 100}px`);
    };
    window.addEventListener("resize", apply);
    apply();
};
