import { createRoot, createSignal, onCleanup } from "solid-js";
import { createStore, produce, reconcile, unwrap } from "solid-js/store";
import { api, HelperConfig, HelperState } from "./api";
import { DEFAULT_CONFIG } from "./mock";

/** Global helper state: polled backend state + editable config. */
export const helper = createRoot(() => {
    const [state, setState] = createSignal<HelperState | null>(null);
    const [config, setConfigStore] = createStore<HelperConfig>(
        structuredClone(DEFAULT_CONFIG),
    );
    const [configLoaded, setConfigLoaded] = createSignal(false);
    const [hotkeyErrors, setHotkeyErrors] = createSignal<string[]>([]);

    let timer: number | undefined;
    let lastLocalChange = 0;
    const poll = async () => {
        try {
            const st = await api.getState();
            setState(st);
            // Dragging the overlay (or its hotkey) saves a new spot in the backend.
            const o = st.overlay;
            if (
                o &&
                Date.now() - lastLocalChange > 1500 &&
                (o.position !== config.overlay.position ||
                    o.x !== config.overlay.x ||
                    o.y !== config.overlay.y)
            ) {
                setConfigStore("overlay", {
                    position: o.position,
                    x: o.x,
                    y: o.y,
                });
            }
        } catch (e) {
            console.warn(e);
        }
    };
    const startPolling = (ms: number) => {
        clearInterval(timer);
        poll();
        timer = setInterval(poll, ms) as unknown as number;
    };

    const loadConfig = async () => {
        try {
            setConfigStore(reconcile(await api.getConfig()));
            setConfigLoaded(true);
        } catch (e) {
            console.warn(e);
        }
    };

    let saveTimer: number | undefined;
    /** Mutate the config and persist it (debounced). */
    const updateConfig = (fn: (c: HelperConfig) => void) => {
        lastLocalChange = Date.now();
        setConfigStore(produce(fn));
        clearTimeout(saveTimer);
        saveTimer = setTimeout(async () => {
            const errors = await api.setConfig(structuredClone(unwrap(config)));
            setHotkeyErrors(errors ?? []);
        }, 250) as unknown as number;
    };

    const resetConfig = async () => {
        setConfigStore(reconcile(await api.resetConfig()));
    };

    onCleanup(() => clearInterval(timer));

    return {
        state,
        config,
        configLoaded,
        loadConfig,
        updateConfig,
        resetConfig,
        startPolling,
        poll,
        hotkeyErrors,
    };
});
