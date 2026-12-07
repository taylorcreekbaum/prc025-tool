// Component palette. Three ways to place a component:
//  - drag an item onto the canvas;
//  - click an item, then click the canvas (Esc cancels);
//  - with the keyboard, Enter on an item places it in the middle of the canvas.
import { memo, type DragEvent, type KeyboardEvent } from "react";
import { focusCanvas, placeAtViewportCenter } from "../canvas/bridge";
import { PALETTE_DRAG_TYPE } from "../canvas/Canvas";
import { ComponentSymbol } from "../canvas/symbols";
import type { Component } from "../engine/bindings";
import { catalogEntry, PALETTE, type ComponentType } from "../model/catalog";
import { useEditor } from "../store/editor";
import { ui, useUi } from "../store/ui";

const ICON_BOX = { width: 30, height: 30 };

interface PaletteItemProps {
  type: ComponentType;
  template: Component | undefined;
  armed: boolean;
}

const PaletteItem = memo(function PaletteItem({ type, template, armed }: PaletteItemProps) {
  const entry = catalogEntry(type);

  const onDragStart = (event: DragEvent<HTMLDivElement>) => {
    event.dataTransfer.setData(PALETTE_DRAG_TYPE, type);
    event.dataTransfer.setData("text/plain", entry.label);
    event.dataTransfer.effectAllowed = "copy";
    ui().setPlacing(null);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    event.stopPropagation();
    ui().setPlacing(null);
    if (placeAtViewportCenter(type)) {
      ui().notify(`${entry.label} placed in the middle of the diagram.`);
    }
  };

  return (
    <div
      className={`palette-item${armed ? " is-armed" : ""}`}
      role="button"
      tabIndex={0}
      draggable
      data-testid={`palette-${type}`}
      aria-pressed={armed}
      aria-label={entry.label}
      title={`${entry.description}. Drag onto the diagram, or click and then click the diagram.`}
      onDragStart={onDragStart}
      onClick={() => {
        ui().setPlacing(armed ? null : type);
        if (!armed) focusCanvas();
      }}
      onKeyDown={onKeyDown}
    >
      <span className="palette-icon">
        {template && (
          <ComponentSymbol component={template} length={type === "bus" ? 60 : undefined} fit={ICON_BOX} />
        )}
      </span>
      <span className="palette-label">{entry.label}</span>
    </div>
  );
});

export function Palette() {
  const defaults = useEditor((state) => state.defaults);
  const placing = useUi((state) => state.placing);

  return (
    <nav className="palette" aria-label="Component palette" data-testid="palette">
      {PALETTE.map((group) => (
        <section key={group.id} className="palette-group" aria-labelledby={`palette-group-${group.id}`}>
          <h2 className="palette-heading" id={`palette-group-${group.id}`}>
            {group.label}
          </h2>
          <div className="palette-items">
            {group.types.map((type) => (
              <PaletteItem
                key={type}
                type={type}
                template={defaults.find((component) => component.type === type)}
                armed={placing === type}
              />
            ))}
          </div>
        </section>
      ))}
    </nav>
  );
}
