import React from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";
import { DashboardRoot } from "./windows/dashboard/DashboardRoot";
import { HudRoot } from "./windows/hud/HudRoot";

const params = new URLSearchParams(window.location.search);
const isHudWindow = params.get("window") === "hud";

createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {isHudWindow ? <HudRoot /> : <DashboardRoot />}
  </React.StrictMode>
);
