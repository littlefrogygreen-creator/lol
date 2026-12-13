/* @refresh reload */
import { render } from "solid-js/web";
import "@fontsource/noto-sans-tc/900.css";
import "@fontsource/anton/400.css";
import "./index.css";
import { Overlay } from "./helper/Overlay";

render(() => <Overlay />, document.getElementById("root") as HTMLElement);
