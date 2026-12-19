import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";
import { Root } from "./app/Root";
import { StartupError } from "./app/StartupError";
import { TemporaryNotice } from "./app/TemporaryNotice";
import { backend } from "./backend";
import { screenFromUrl } from "./app/screens";

// The app, or in the browser preview one screen of the design (`?screen=<name>`). When the engine
// could not start it says why in the address (`?startup-error=`, see src-tauri/src/app.rs).
const screen = screenFromUrl(!backend.real);
// Without a system keyring a first start is a temporary session (`?temporary-session`).
const query = new URLSearchParams(location.search);
const startupError = query.get("startup-error");
const app = screen === undefined ? <Root /> : screen;

createRoot(document.getElementById("root")!).render(<StrictMode>{startupError !== null ? <StartupError reason={startupError} /> : <>{app}{query.has("temporary-session") && <TemporaryNotice />}</>}</StrictMode>);
