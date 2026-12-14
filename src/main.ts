import "@fontsource-variable/inter";
import "./lib/styles/tokens.css";
import "./lib/styles/base.css";

import { mount } from "svelte";
import App from "./App.svelte";

const app = mount(App, { target: document.getElementById("app")! });

export default app;
