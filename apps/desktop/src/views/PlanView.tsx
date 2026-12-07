import { useState } from "react";
import { ExamFacts } from "../components/ExamFacts";
import { Icon } from "../icons/Icon";
import { tint } from "../lib/color";
import { useLibrary } from "../data/library";
import { SESSIONS, type Project, type Session } from "../data/sample";
import { addDays, mondayOf, relativeDays, shortDate, startOfToday } from "../lib/dates";
import type { View } from "../view";

const WEEKS = 5;
const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MAX_IN_CELL = 4;

/** The project colour mixed into black, for blocks that stay calm on an OLED screen. */

interface PlanViewProps {
  onNavigate: (view: View) => void;
}

export function PlanView({ onNavigate }: PlanViewProps) {
  const today = startOfToday();
  const firstDay = mondayOf(today);
  const firstOffset = Math.round((firstDay.getTime() - today.getTime()) / 86_400_000);
  const [selected, setSelected] = useState(0);

  const offsets = Array.from({ length: WEEKS * 7 }, (_, index) => firstOffset + index);

  return (
    <div className="flex h-full">
      <section className="flex min-w-0 flex-1 flex-col px-5 py-6">
        <h1 className="mb-4 text-xl font-semibold tracking-tight">
          {today.toLocaleDateString("en-GB", { month: "long", year: "numeric" })}
        </h1>
        <div className="grid grid-cols-7 pb-2 text-xs text-faint">
          {WEEKDAYS.map((weekday) => (
            <div key={weekday} className="px-2">
              {weekday}
            </div>
          ))}
        </div>
        <div className="grid flex-1 grid-cols-7 grid-rows-5 overflow-hidden rounded-lg border border-line">
          {offsets.map((offset) => (
            <DayCell
              key={offset}
              offset={offset}
              date={addDays(today, offset)}
              selected={offset === selected}
              onSelect={() => setSelected(offset)}
            />
          ))}
        </div>
      </section>

      <DayAgenda offset={selected} date={addDays(today, selected)} onNavigate={onNavigate} />
    </div>
  );
}

const examsOn = (projects: Project[], offset: number): Project[] =>
  projects.filter((project) => project.exam?.inDays === offset);

/** The day's sessions with their projects; sessions of a project that isn't stored are left out. */
const sessionsOn = (projects: Project[], offset: number): { session: Session; project: Project }[] =>
  SESSIONS.filter((session) => session.day === offset).flatMap((session) => {
    const project = projects.find((candidate) => candidate.id === session.project);
    return project ? [{ session, project }] : [];
  });
interface DayCellProps {
  offset: number;
  date: Date;
  selected: boolean;
  onSelect: () => void;
}

function DayCell({ offset, date, selected, onSelect }: DayCellProps) {
  const { projects } = useLibrary();
  const exams = examsOn(projects, offset);
  const sessions = sessionsOn(projects, offset);
  const hidden = Math.max(0, exams.length + sessions.length - MAX_IN_CELL);

  return (
    <button
      type="button"
      onClick={onSelect}
      className={`flex min-h-0 flex-col gap-1.5 overflow-hidden border-line p-1.5 text-left transition-colors duration-150 [&:not(:nth-child(7n))]:border-r [&:nth-child(n+8)]:border-t ${
        selected ? "bg-hover" : "hover:bg-raised"
      } ${offset < 0 ? "opacity-40" : ""}`}
    >
      <span
        className={`flex size-6 shrink-0 items-center justify-center rounded-full text-xs ${
          offset === 0 ? "bg-text font-medium text-bg" : "text-muted"
        }`}
      >
        {date.getDate()}
      </span>
      {exams.map((project) => (
        <span
          key={project.id}
          className="flex items-center gap-1.5 rounded-md px-2 py-1.5 text-xs font-semibold text-bg"
          style={{ background: project.color }}
        >
          <Icon name="cap" className="size-4 shrink-0" />
          <span className="truncate">{project.name} exam</span>
        </span>
      ))}
      {sessions.slice(0, Math.max(0, MAX_IN_CELL - exams.length)).map(({ session, project }) => (
        <span
          key={`${session.project}-${session.title}`}
          className="truncate rounded-md px-2 py-1.5 text-xs font-medium"
          style={{ background: tint(project.color, 30) }}
        >
          {session.title}
        </span>
      ))}
      {hidden > 0 && <span className="px-1 text-xs text-faint">+{hidden} more</span>}
    </button>
  );
}

interface DayAgendaProps {
  offset: number;
  date: Date;
  onNavigate: (view: View) => void;
}

function DayAgenda({ offset, date, onNavigate }: DayAgendaProps) {
  const { projects } = useLibrary();
  const exams = examsOn(projects, offset);
  const sessions = sessionsOn(projects, offset);
  const minutes = sessions.reduce((total, { session }) => total + session.minutes, 0);
  const relative = relativeDays(offset);

  return (
    <aside className="flex w-72 shrink-0 flex-col gap-3 overflow-y-auto border-l border-line p-6">
      <div className="mb-1">
        <h2 className="text-base font-semibold">{shortDate(date)}</h2>
        <p className="text-muted">
          {relative.charAt(0).toUpperCase() + relative.slice(1)}
          {minutes > 0 && ` · ${minutes} min`}
        </p>
      </div>

      {exams.map((project) => (
        <ExamCard key={project.id} project={project} />
      ))}

      {sessions.map(({ session, project }) => (
        <button
          type="button"
          key={`${session.project}-${session.title}`}
          onClick={() => onNavigate(sessionPlace(session, project))}
          className="flex items-start gap-2.5 rounded-lg p-3 text-left transition hover:brightness-125"
          style={{ background: tint(project.color, 26) }}
        >
          <span className="flex-1">
            {session.title}
            <span className="block text-xs text-muted">
              {project.name} · {session.kind}
            </span>
          </span>
          <span className="font-mono text-xs text-muted">{session.minutes}m</span>
        </button>
      ))}

      {exams.length === 0 && sessions.length === 0 && <p className="text-faint">Nothing planned.</p>}
    </aside>
  );
}

/**
 * Where a session opens: the page of the idea it's named after, where the learner starts the lesson.
 * A session that matches no idea, like a practice exam, opens its project until sessions have pages
 * of their own.
 */
function sessionPlace(session: Session, project: Project): View {
  const idea = project.ideas.find((candidate) => candidate.label === session.title);
  return { kind: "project", id: project.id, idea: idea?.id };
}

function ExamCard({ project }: { project: Project }) {
  if (!project.exam) return null;
  return (
    <div className="overflow-hidden rounded-lg" style={{ background: tint(project.color, 22) }}>
      <div className="flex items-center gap-2 px-3 py-2.5 font-semibold text-bg" style={{ background: project.color }}>
        <Icon name="cap" className="size-4" />
        {project.name} exam
      </div>
      <div className="p-3 text-xs">
        <ExamFacts exam={project.exam} color={project.color} />
      </div>
    </div>
  );
}
