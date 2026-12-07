import type { IconName } from "../icons/Icon";
import type { SourceKind } from "./commands";

export const SOURCE_ICON: Record<SourceKind, IconName> = {
  pdf: "page",
  slides: "slides",
  document: "notes",
  image: "image",
  video: "transcript",
  web: "chain",
  notes: "notes",
};

export const SOURCE_KIND: Record<SourceKind, string> = {
  pdf: "PDF",
  slides: "Slides",
  document: "Document",
  image: "Image",
  video: "Video",
  web: "Web page",
  notes: "Note",
};
