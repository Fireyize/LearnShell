// The learner's categories and projects with their idea graphs, loaded from wherever the data
// lives: this computer or the connected server. Sessions aren't stored yet, so they still come
// from the sample data, matched by project id.
import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { isIconName } from "../icons/Icon";
import { api, seedLocal } from "../lib/commands";
import { addDays, startOfToday } from "../lib/dates";
import { CATEGORIES, PROJECTS, type Idea, type IdeaState, type Project } from "./sample";

interface StoredCategory {
  id: string;
  name: string;
  position: number;
}

interface StoredProject {
  id: string;
  categoryId: string;
  name: string;
  icon: string;
  color: string;
  goal: string;
  exam: { date: string; professor: string; place: string; format: string; allowed: string } | null;
}

interface StoredGraph {
  projectId: string;
  current: string | null;
  ideas: StoredIdea[];
}

interface StoredIdea {
  id: string;
  title: string;
  icon: string;
  state: IdeaState;
  buildsOn: string[];
  /** Missing from a server too old to keep them. */
  sources?: string[];
}

interface Library {
  /** Category names in sidebar order. */
  categories: string[];
  projects: Project[];
  projectById: (id: string) => Project | undefined;
  /** Loads everything again, for example after the data moved to another place. */
  reload: () => Promise<void>;
}

const LibraryContext = createContext<Library | null>(null);

export function useLibrary(): Library {
  const library = useContext(LibraryContext);
  if (!library) throw new Error("useLibrary needs a LibraryProvider around it.");
  return library;
}

/** Loads the library, then shows `children`. Until then the window stays black. */
export function LibraryProvider({ children }: { children: ReactNode }) {
  const [data, setData] = useState<{ categories: string[]; projects: Project[] } | null>(null);

  const reload = useCallback(async () => {
    try {
      const [categories, projects] = await Promise.all([
        api<StoredCategory[]>("GET", "/categories"),
        api<StoredProject[]>("GET", "/projects"),
      ]);
      const graphs = await loadGraphs();
      const names = new Map(categories.map((category) => [category.id, category.name]));
      setData({
        categories: categories.map((category) => category.name),
        projects: projects.map((project) =>
          toProject(project, names.get(project.categoryId) ?? "", graphs?.get(project.id)),
        ),
      });
    } catch {
      // The server can't be reached: show no projects. Settings says what's wrong.
      setData({ categories: [], projects: [] });
    }
  }, []);

  useEffect(() => {
    seedLocal(sampleLibrary())
      .catch(() => false)
      .then(reload);
  }, [reload]);

  if (!data) return null;
  const projectById = (id: string) => data.projects.find((project) => project.id === id);
  return <LibraryContext value={{ ...data, projectById, reload }}>{children}</LibraryContext>;
}

/**
 * Every project's idea graph by project id, or `null` from a server too old to store them. A sample
 * project without ideas gets its sample graph stored first.
 */
async function loadGraphs(): Promise<Map<string, StoredGraph> | null> {
  let graphs: StoredGraph[];
  try {
    graphs = await api<StoredGraph[]>("GET", "/graphs");
  } catch {
    return null;
  }
  const filled = await Promise.all(
    graphs.map(async (graph) => {
      const sample = PROJECTS.find((project) => project.id === graph.projectId);
      if (graph.ideas.length > 0 || !sample) return graph;
      return api<StoredGraph>("PUT", `/projects/${graph.projectId}/graph`, sampleGraph(sample)).catch(() => graph);
    }),
  );
  return new Map(filled.map((graph) => [graph.projectId, graph]));
}

/** A sample project's graph, the way the server stores it. */
function sampleGraph(project: Project): Omit<StoredGraph, "projectId"> {
  return {
    current: project.current,
    ideas: project.ideas.map((idea) => ({
      id: idea.id,
      title: idea.label,
      icon: idea.icon,
      state: idea.state,
      buildsOn: project.edges.filter(([, to]) => to === idea.id).map(([from]) => from),
    })),
  };
}

function toProject(stored: StoredProject, category: string, graph: StoredGraph | undefined): Project {
  const sample = PROJECTS.find((project) => project.id === stored.id);
  // Without stored graphs (a server too old to keep them), the sample graph stands in.
  const ideas: Idea[] = graph
    ? graph.ideas.map((idea) => ({
        id: idea.id,
        label: idea.title,
        icon: isIconName(idea.icon) ? idea.icon : "sparkle",
        state: idea.state,
        sources: idea.sources ?? [],
      }))
    : (sample?.ideas ?? []);
  const edges: [string, string][] = graph
    ? graph.ideas.flatMap((idea) => idea.buildsOn.map((from): [string, string] => [from, idea.id]))
    : (sample?.edges ?? []);
  return {
    id: stored.id,
    name: stored.name,
    category,
    icon: isIconName(stored.icon) ? stored.icon : "sparkle",
    color: stored.color,
    goal: stored.goal,
    exam: stored.exam && {
      inDays: daysUntil(stored.exam.date),
      professor: stored.exam.professor,
      place: stored.exam.place,
      format: stored.exam.format,
      allowed: stored.exam.allowed,
    },
    ideas,
    edges,
    current: graph ? graph.current : (sample?.current ?? null),
  };
}

/** Whole days from today to `date` ("YYYY-MM-DD"), counted in local time. */
function daysUntil(date: string): number {
  // A date and time without a zone is read as local time, so the exam day doesn't shift.
  return Math.round((new Date(`${date}T00:00`).getTime() - startOfToday().getTime()) / 86_400_000);
}

function isoDate(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** The sample categories and projects, as first data for a new store on this computer. */
function sampleLibrary() {
  const categories = CATEGORIES.map((name) => ({ id: crypto.randomUUID(), name }));
  const idOf = new Map(categories.map((category) => [category.name, category.id]));
  const today = startOfToday();
  return {
    categories,
    projects: PROJECTS.map((project) => ({
      id: project.id,
      categoryId: idOf.get(project.category),
      name: project.name,
      icon: project.icon,
      color: project.color,
      goal: project.goal,
      exam: project.exam && {
        date: isoDate(addDays(today, project.exam.inDays)),
        professor: project.exam.professor,
        place: project.exam.place,
        format: project.exam.format,
        allowed: project.exam.allowed,
      },
    })),
  };
}
