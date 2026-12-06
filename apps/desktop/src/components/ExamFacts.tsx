import type { Exam } from "../data/sample";
import { Icon, type IconName } from "../icons/Icon";

const FACTS: { key: "format" | "professor" | "place" | "allowed"; icon: IconName; label: string }[] = [
  { key: "format", icon: "format", label: "Format" },
  { key: "professor", icon: "teacher", label: "Professor" },
  { key: "place", icon: "pin", label: "Place" },
  { key: "allowed", icon: "allowed", label: "Allowed" },
];

interface ExamFactsProps {
  exam: Exam;
  color: string;
  /** Side by side in a project header, stacked in the narrow plan panel. */
  inline?: boolean;
}

/** An exam's format, professor, place and allowed aids, each behind its own icon. */
export function ExamFacts({ exam, color, inline }: ExamFactsProps) {
  return (
    <ul className={inline ? "flex flex-wrap gap-x-6 gap-y-2" : "flex flex-col gap-2"}>
      {FACTS.map((fact) => (
        <li key={fact.key} title={fact.label} className="flex items-center gap-2">
          <Icon name={fact.icon} className="size-4 shrink-0" color={color} />
          <span>{exam[fact.key]}</span>
        </li>
      ))}
    </ul>
  );
}
