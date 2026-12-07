import { useEffect } from "react";
import { createPortal } from "react-dom";

/**
 * A picture shown large over the whole window, on black, fitted to the window and never bigger than
 * itself. A click anywhere or Escape closes it; Escape does nothing else.
 */
export function ImageView({ src, alt, onClose }: { src: string; alt: string; onClose: () => void }) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  return createPortal(
    <div className="fixed inset-0 z-30 flex animate-fade items-center justify-center bg-black p-8"
      onClick={(event) => {
        // Portal events still bubble to the picture that opened this; it must not reopen it.
        event.stopPropagation();
        onClose();
      }}
    >
      <img src={src} alt={alt} className="max-h-full max-w-full animate-pop object-contain" />
    </div>,
    document.body,
  );
}
