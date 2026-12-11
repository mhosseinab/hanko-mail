import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";
import { Root } from "./app/Root";
import { backend } from "./backend";
import { screenFromUrl } from "./app/screens";

// The app, or in the browser preview one screen of the design (`?screen=<name>`).
const screen = screenFromUrl(!backend.real);

createRoot(document.getElementById("root")!).render(<StrictMode>{screen === undefined ? <Root /> : screen}</StrictMode>);
