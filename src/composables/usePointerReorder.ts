import { onUnmounted, ref, type Ref } from "vue";

export interface UsePointerReorderOptions {
  containerRef: Ref<HTMLElement | null>;
  itemSelector?: string;
  axis?: "both" | "x" | "y";
  threshold?: number;
  disabled?: () => boolean;
  onDragStart?: (id: number) => void;
  onReorder: (draggedId: number, targetId: number) => void;
}

/**
 * Pointer-events based drag-and-drop reordering composable.
 *
 * Uses Pointer Events instead of HTML5 `draggable` so reordering works reliably inside
 * Tauri 2 Windows WebView2 even when native external file `dragDropEnabled: true` is active.
 */
export function usePointerReorder(options: UsePointerReorderOptions) {
  const itemSelector = options.itemSelector || "[data-reorder-id]";
  const axis = options.axis || "both";
  const threshold = options.threshold ?? 6;

  const draggingId = ref<number | null>(null);
  const dragOverId = ref<number | null>(null);

  let activePointerId: number | null = null;
  let pendingId: number | null = null;
  let pendingEl: HTMLElement | null = null;
  let startX = 0;
  let startY = 0;
  let offsetX = 0;
  let offsetY = 0;
  let ghostEl: HTMLElement | null = null;
  let suppressClickTimer: number | null = null;
  let autoScrollRaf: number | null = null;
  let lastClientX = 0;
  let lastClientY = 0;

  function findScrollContainer(el: HTMLElement | null): HTMLElement | null {
    let cur = el;
    while (cur && cur !== document.body) {
      const style = window.getComputedStyle(cur);
      const canScrollY =
        (style.overflowY === "auto" || style.overflowY === "scroll") &&
        cur.scrollHeight > cur.clientHeight;
      const canScrollX =
        (style.overflowX === "auto" || style.overflowX === "scroll") &&
        cur.scrollWidth > cur.clientWidth;
      if ((axis !== "x" && canScrollY) || (axis !== "y" && canScrollX)) {
        return cur;
      }
      cur = cur.parentElement;
    }
    return null;
  }

  function createGhost(source: HTMLElement, rect: DOMRect) {
    const clone = source.cloneNode(true) as HTMLElement;
    clone.removeAttribute("data-reorder-id");
    clone.style.position = "fixed";
    clone.style.left = `${rect.left}px`;
    clone.style.top = `${rect.top}px`;
    clone.style.width = `${rect.width}px`;
    clone.style.height = `${rect.height}px`;
    clone.style.margin = "0";
    clone.style.pointerEvents = "none";
    clone.style.zIndex = "9999";
    clone.style.opacity = "0.92";
    clone.style.transform = "scale(1.03)";
    clone.style.boxShadow = "var(--shadow-lg)";
    clone.style.transition = "none";
    clone.style.willChange = "transform, left, top";
    document.body.appendChild(clone);
    ghostEl = clone;
  }

  function positionGhost(clientX: number, clientY: number) {
    if (!ghostEl) return;
    const x = axis === "y" ? startX - offsetX : clientX - offsetX;
    const y = axis === "x" ? startY - offsetY : clientY - offsetY;
    ghostEl.style.left = `${x}px`;
    ghostEl.style.top = `${y}px`;
  }

  function detectTarget(clientX: number, clientY: number): number | null {
    const container = options.containerRef.value;
    if (!container) return null;

    const nodes = container.querySelectorAll<HTMLElement>(itemSelector);
    for (const el of nodes) {
      const rawId = el.dataset.reorderId;
      if (!rawId) continue;
      const id = Number(rawId);
      if (!Number.isFinite(id)) continue;

      const rect = el.getBoundingClientRect();
      const insideX = clientX >= rect.left && clientX <= rect.right;
      const insideY = clientY >= rect.top && clientY <= rect.bottom;

      if (axis === "x" && insideX && clientY >= rect.top - 18 && clientY <= rect.bottom + 18) {
        return id;
      }
      if (axis === "y" && insideY && clientX >= rect.left - 18 && clientX <= rect.right + 18) {
        return id;
      }
      if (axis === "both" && insideX && insideY) {
        return id;
      }
    }
    return null;
  }

  function stopAutoScroll() {
    if (autoScrollRaf !== null) {
      cancelAnimationFrame(autoScrollRaf);
      autoScrollRaf = null;
    }
  }

  function stepAutoScroll() {
    if (draggingId.value === null) {
      stopAutoScroll();
      return;
    }

    const scroller = findScrollContainer(options.containerRef.value);
    if (scroller) {
      const rect = scroller.getBoundingClientRect();
      const edge = 48;
      if (axis !== "x") {
        if (lastClientY < rect.top + edge) {
          scroller.scrollTop -= Math.ceil(((rect.top + edge - lastClientY) / edge) * 10);
        } else if (lastClientY > rect.bottom - edge) {
          scroller.scrollTop += Math.ceil(((lastClientY - (rect.bottom - edge)) / edge) * 10);
        }
      }
      if (axis !== "y") {
        if (lastClientX < rect.left + edge) {
          scroller.scrollLeft -= Math.ceil(((rect.left + edge - lastClientX) / edge) * 10);
        } else if (lastClientX > rect.right - edge) {
          scroller.scrollLeft += Math.ceil(((lastClientX - (rect.right - edge)) / edge) * 10);
        }
      }
    }

    const hovered = detectTarget(lastClientX, lastClientY);
    if (hovered !== null) {
      dragOverId.value = hovered;
    }
    autoScrollRaf = requestAnimationFrame(stepAutoScroll);
  }

  function swallowNextClick(e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    e.stopImmediatePropagation();
  }

  function cleanupListeners() {
    window.removeEventListener("pointermove", onPointerMove, true);
    window.removeEventListener("pointerup", onPointerUp, true);
    window.removeEventListener("pointercancel", onPointerCancel, true);
    window.removeEventListener("keydown", onKeydown, true);
  }

  function clearDragState(suppressClick: boolean) {
    stopAutoScroll();
    cleanupListeners();

    if (ghostEl) {
      ghostEl.remove();
      ghostEl = null;
    }
    delete document.body.dataset.reordering;

    draggingId.value = null;
    dragOverId.value = null;
    activePointerId = null;
    pendingId = null;
    pendingEl = null;

    if (suppressClick) {
      window.addEventListener("click", swallowNextClick, true);
      if (suppressClickTimer !== null) {
        clearTimeout(suppressClickTimer);
      }
      suppressClickTimer = window.setTimeout(() => {
        window.removeEventListener("click", swallowNextClick, true);
        suppressClickTimer = null;
      }, 140);
    }
  }

  function onPointerMove(e: PointerEvent) {
    if (activePointerId !== null && e.pointerId !== activePointerId) return;
    if (pendingId === null || !pendingEl) return;

    lastClientX = e.clientX;
    lastClientY = e.clientY;

    if (draggingId.value === null) {
      const dx = e.clientX - startX;
      const dy = e.clientY - startY;
      if (Math.hypot(dx, dy) < threshold) {
        return;
      }

      const rect = pendingEl.getBoundingClientRect();
      offsetX = startX - rect.left;
      offsetY = startY - rect.top;
      draggingId.value = pendingId;
      dragOverId.value = pendingId;
      document.body.dataset.reordering = "true";
      createGhost(pendingEl, rect);
      options.onDragStart?.(pendingId);
      autoScrollRaf = requestAnimationFrame(stepAutoScroll);
    }

    e.preventDefault();
    positionGhost(e.clientX, e.clientY);
    const hit = detectTarget(e.clientX, e.clientY);
    if (hit !== null) {
      dragOverId.value = hit;
    }
  }

  function onPointerUp(e: PointerEvent) {
    if (activePointerId !== null && e.pointerId !== activePointerId) return;

    const fromId = draggingId.value;
    const toId = dragOverId.value;
    const wasDragging = fromId !== null;

    clearDragState(wasDragging);

    if (wasDragging && toId !== null && fromId !== toId) {
      options.onReorder(fromId, toId);
    }
  }

  function onPointerCancel(e: PointerEvent) {
    if (activePointerId !== null && e.pointerId !== activePointerId) return;
    clearDragState(draggingId.value !== null);
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && draggingId.value !== null) {
      e.preventDefault();
      e.stopPropagation();
      clearDragState(false);
    }
  }

  function onItemPointerDown(e: PointerEvent, id: number) {
    if (e.button !== 0) return;
    if (options.disabled?.()) return;

    const target = e.target as HTMLElement | null;
    if (
      target &&
      target.closest('[data-no-drag], input, textarea, select, [contenteditable="true"]')
    ) {
      return;
    }

    const itemEl = e.currentTarget as HTMLElement | null;
    if (!itemEl) return;

    activePointerId = e.pointerId;
    pendingId = id;
    pendingEl = itemEl;
    startX = e.clientX;
    startY = e.clientY;
    lastClientX = e.clientX;
    lastClientY = e.clientY;

    window.addEventListener("pointermove", onPointerMove, true);
    window.addEventListener("pointerup", onPointerUp, true);
    window.addEventListener("pointercancel", onPointerCancel, true);
    window.addEventListener("keydown", onKeydown, true);
  }

  onUnmounted(() => {
    clearDragState(false);
    if (suppressClickTimer !== null) {
      clearTimeout(suppressClickTimer);
      suppressClickTimer = null;
    }
    window.removeEventListener("click", swallowNextClick, true);
  });

  return {
    draggingId,
    dragOverId,
    onItemPointerDown,
  };
}
