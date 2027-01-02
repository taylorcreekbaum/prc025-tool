// Entry of the plot gallery: a page for looking at the plots on test data,
// in both themes. The development server serves it at
// /src/plots/gallery/index.html; the production build starts at the
// index.html of the application and never reaches this file.
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../../styles/app.css";
import "./gallery.css";
import { Gallery } from "./Gallery";

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <Gallery />
    </StrictMode>,
  );
}
