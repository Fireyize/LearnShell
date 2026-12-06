// Sample data for the prototype. It stands in for the server database until syncing is built.
import type { LucideIcon } from "lucide-react";
import {
  Axis3d,
  Boxes,
  Brain,
  ChartColumn,
  Clock,
  Code,
  Compass,
  Cpu,
  Database,
  Dices,
  GitMerge,
  Gauge,
  Grid3x3,
  Key,
  Layers,
  Link,
  Lock,
  Mountain,
  MoveUpRight,
  Network,
  Percent,
  Repeat,
  Scale,
  Shuffle,
  Sigma,
  Sparkle,
  SquareFunction,
  Table,
  Target,
  Timer,
  TrendingDown,
  Undo2,
  Workflow,
} from "lucide-react";

/** How well an idea is held right now, judged from the learner's answers. */
export type IdeaState = "solid" | "fading" | "new";

export interface Idea {
  id: string;
  label: string;
  icon: LucideIcon;
  state: IdeaState;
}

export type SourceKind = "pdf" | "slides" | "transcript" | "notes";

export interface Source {
  kind: SourceKind;
  name: string;
}

/** What the learner needs to know about an exam; the format decides how to prepare. */
export interface Exam {
  /** Days from today. */
  inDays: number;
  professor: string;
  place: string;
  format: string;
  allowed: string;
}

export interface Project {
  id: string;
  name: string;
  category: string;
  icon: LucideIcon;
  /** Marks the project in the calendar. */
  color: string;
  exam: Exam | null;
  goal: string;
  ideas: Idea[];
  /** [prerequisite, idea that builds on it] */
  edges: [string, string][];
  /** The idea the learner is working on now. */
  current: string | null;
  sources: Source[];
}

export type SessionKind = "Learn" | "Review" | "Practice exam";

export interface Session {
  /** Days from today; negative days are in the past. */
  day: number;
  project: string;
  title: string;
  kind: SessionKind;
  minutes: number;
}

export interface ChatMessage {
  from: "you" | "agent";
  text: string;
}

export const CATEGORIES = ["University", "Programming"];

export const PROJECTS: Project[] = [
  {
    id: "ml",
    name: "ML Engineering",
    category: "University",
    icon: Brain,
    color: "#60a5fa",
    exam: { inDays: 8, professor: "Prof. Keller", place: "Hall A", format: "Written, 90 min, open questions", allowed: "One handwritten A4 sheet" },
    goal: "Pass the exam",
    current: "gd",
    ideas: [
      { id: "derivatives", label: "Derivatives", icon: SquareFunction, state: "solid" },
      { id: "vectors", label: "Vectors", icon: MoveUpRight, state: "solid" },
      { id: "loss", label: "Loss functions", icon: TrendingDown, state: "solid" },
      { id: "chain", label: "Chain rule", icon: Link, state: "fading" },
      { id: "gradient", label: "Gradient", icon: Compass, state: "fading" },
      { id: "compgraph", label: "Computation graphs", icon: Network, state: "new" },
      { id: "gd", label: "Gradient descent", icon: Mountain, state: "new" },
      { id: "lr", label: "Learning rate", icon: Gauge, state: "new" },
      { id: "sgd", label: "Stochastic gradient descent", icon: Shuffle, state: "new" },
      { id: "backprop", label: "Backpropagation", icon: Undo2, state: "new" },
      { id: "training", label: "Training neural networks", icon: Brain, state: "new" },
    ],
    edges: [
      ["derivatives", "gradient"],
      ["vectors", "gradient"],
      ["derivatives", "chain"],
      ["gradient", "gd"],
      ["loss", "gd"],
      ["gd", "lr"],
      ["gd", "sgd"],
      ["chain", "backprop"],
      ["compgraph", "backprop"],
      ["backprop", "training"],
      ["sgd", "training"],
      ["lr", "training"],
    ],
    sources: [
      { kind: "pdf", name: "Lecture 07 – Optimisation.pdf" },
      { kind: "notes", name: "Professor notes, weeks 1–6.pdf" },
      { kind: "slides", name: "Backpropagation.pptx" },
      { kind: "transcript", name: "Lecture 08 video transcript.txt" },
    ],
  },
  {
    id: "la",
    name: "Linear Algebra",
    category: "University",
    icon: Sigma,
    color: "#a78bfa",
    exam: { inDays: 10, professor: "Dr. Novak", place: "Room 2.104", format: "Written, 120 min, calculations and proofs", allowed: "Nothing" },
    goal: "Pass the exam",
    current: "det",
    ideas: [
      { id: "vectors", label: "Vectors", icon: MoveUpRight, state: "solid" },
      { id: "matmul", label: "Matrix multiplication", icon: Grid3x3, state: "solid" },
      { id: "linmaps", label: "Linear maps", icon: Axis3d, state: "fading" },
      { id: "det", label: "Determinants", icon: Scale, state: "fading" },
      { id: "eigen", label: "Eigenvalues", icon: Sparkle, state: "new" },
    ],
    edges: [
      ["vectors", "linmaps"],
      ["matmul", "det"],
      ["linmaps", "eigen"],
      ["det", "eigen"],
    ],
    sources: [{ kind: "pdf", name: "Script, chapter 4.pdf" }],
  },
  {
    id: "st",
    name: "Statistics",
    category: "University",
    icon: ChartColumn,
    color: "#f472b6",
    exam: { inDays: 12, professor: "Prof. Lindqvist", place: "Hall C", format: "Multiple choice, 60 min", allowed: "Calculator" },
    goal: "Pass the exam",
    current: "pvalues",
    ideas: [
      { id: "rv", label: "Random variables", icon: Dices, state: "solid" },
      { id: "sampling", label: "Sampling distributions", icon: Layers, state: "new" },
      { id: "pvalues", label: "p-values", icon: Percent, state: "fading" },
      { id: "tests", label: "Hypothesis tests", icon: Target, state: "new" },
    ],
    edges: [
      ["rv", "sampling"],
      ["sampling", "tests"],
      ["pvalues", "tests"],
    ],
    sources: [{ kind: "pdf", name: "Exercise sheet 9.pdf" }],
  },
  {
    id: "db",
    name: "Databases",
    category: "University",
    icon: Database,
    color: "#22d3ee",
    exam: { inDays: 16, professor: "Dr. Brandt", place: "Online", format: "Written, 90 min, SQL and design tasks", allowed: "Open book" },
    goal: "Pass the exam",
    current: null,
    ideas: [
      { id: "relational", label: "Relational model", icon: Table, state: "solid" },
      { id: "joins", label: "Joins", icon: GitMerge, state: "new" },
      { id: "indexes", label: "Indexes", icon: Key, state: "new" },
      { id: "queryopt", label: "Query optimisation", icon: Gauge, state: "new" },
    ],
    edges: [
      ["relational", "joins"],
      ["joins", "queryopt"],
      ["indexes", "queryopt"],
    ],
    sources: [],
  },
  {
    id: "os",
    name: "Operating Systems",
    category: "University",
    icon: Cpu,
    color: "#fb7185",
    exam: { inDays: 22, professor: "Prof. Osei", place: "Room 1.012", format: "Oral, 20 min", allowed: "Nothing" },
    goal: "Pass the exam",
    current: null,
    ideas: [
      { id: "processes", label: "Processes and threads", icon: Boxes, state: "new" },
      { id: "ctx", label: "Context switches", icon: Repeat, state: "new" },
      { id: "sched", label: "Scheduling", icon: Timer, state: "new" },
    ],
    edges: [
      ["processes", "ctx"],
      ["ctx", "sched"],
      ["processes", "sched"],
    ],
    sources: [],
  },
  {
    id: "rs",
    name: "Rust",
    category: "Programming",
    icon: Code,
    color: "#94a3b8",
    exam: null,
    goal: "Build the LearnShell server",
    current: "borrowing",
    ideas: [
      { id: "ownership", label: "Ownership", icon: Lock, state: "solid" },
      { id: "borrowing", label: "Borrowing", icon: Link, state: "fading" },
      { id: "lifetimes", label: "Lifetimes", icon: Clock, state: "new" },
      { id: "async", label: "Async", icon: Workflow, state: "new" },
    ],
    edges: [
      ["ownership", "borrowing"],
      ["borrowing", "lifetimes"],
      ["borrowing", "async"],
    ],
    sources: [{ kind: "notes", name: "The Rust Book, chapter 4.md" }],
  },
];

const session = (day: number, project: string, title: string, kind: SessionKind, minutes: number): Session => ({
  day,
  project,
  title,
  kind,
  minutes,
});

export const SESSIONS: Session[] = [
  session(-6, "ml", "Derivatives", "Learn", 40),
  session(-5, "la", "Matrix multiplication", "Learn", 40),
  session(-4, "st", "Random variables", "Learn", 30),
  session(-3, "ml", "Loss functions", "Learn", 35),
  session(-2, "rs", "Ownership", "Learn", 30),
  session(-1, "ml", "Gradient", "Learn", 40),
  session(-1, "la", "Linear maps", "Learn", 40),
  session(0, "ml", "Gradient descent", "Learn", 40),
  session(0, "la", "Determinants", "Review", 15),
  session(0, "st", "p-values", "Learn", 30),
  session(1, "ml", "Learning rate", "Learn", 35),
  session(1, "ml", "Chain rule", "Review", 15),
  session(1, "db", "Relational model", "Review", 15),
  session(2, "ml", "Backpropagation", "Learn", 45),
  session(2, "st", "Sampling distributions", "Learn", 30),
  session(2, "rs", "Borrowing", "Review", 15),
  session(3, "la", "Eigenvalues", "Learn", 45),
  session(3, "ml", "Computation graphs", "Learn", 30),
  session(4, "ml", "Stochastic gradient descent", "Learn", 35),
  session(4, "st", "Hypothesis tests", "Learn", 40),
  session(5, "ml", "Practice exam 1", "Practice exam", 60),
  session(5, "db", "Joins", "Learn", 30),
  session(6, "ml", "Training neural networks", "Learn", 45),
  session(6, "la", "Practice exam 1", "Practice exam", 60),
  session(7, "ml", "Practice exam 2", "Practice exam", 60),
  session(7, "st", "Random variables", "Review", 15),
  session(8, "la", "Eigenvalues", "Review", 20),
  session(8, "st", "Practice exam 1", "Practice exam", 60),
  session(9, "la", "Practice exam 2", "Practice exam", 60),
  session(9, "db", "Indexes", "Learn", 35),
  session(10, "st", "p-values", "Review", 15),
  session(10, "os", "Processes and threads", "Learn", 30),
  session(11, "st", "Practice exam 2", "Practice exam", 60),
  session(11, "db", "Query optimisation", "Learn", 40),
  session(12, "db", "Joins", "Review", 15),
  session(12, "os", "Context switches", "Learn", 30),
  session(13, "db", "Practice exam 1", "Practice exam", 60),
  session(13, "os", "Scheduling", "Learn", 40),
  session(14, "db", "Indexes", "Review", 15),
  session(14, "rs", "Lifetimes", "Learn", 30),
  session(15, "db", "Practice exam 2", "Practice exam", 60),
  session(16, "os", "Processes and threads", "Review", 15),
  session(17, "os", "Practice exam 1", "Practice exam", 60),
  session(18, "os", "Context switches", "Review", 15),
  session(19, "os", "Scheduling", "Review", 20),
  session(20, "os", "Practice exam 2", "Practice exam", 60),
  session(21, "os", "Processes and threads", "Review", 15),
];

/** The agent and model the general chat runs on. */
export const CHAT_MODEL = "Claude Code · Opus 5.5";

export const CHAT: ChatMessage[] = [
  {
    from: "you",
    text: "I put my Databases lecture slides in Downloads. Make a project for the exam on the 22nd.",
  },
  {
    from: "agent",
    text: "Done. Databases is under University now, with the exam on Tue 22 Dec. I added the 9 slide decks as sources and found 4 core ideas so far. Should I fit it into your plan?",
  },
  { from: "you", text: "Yes, but keep ML first. That exam is the closest." },
  {
    from: "agent",
    text: "Got it. ML Engineering stays first every day until Mon 14 Dec. Databases starts with short reviews and takes over after your Statistics exam.",
  },
];

/** Each project's own chat, for changing its tree, sources and practice material. */
export const PROJECT_CHAT: Record<string, ChatMessage[]> = {
  ml: [
    { from: "you", text: "Chain rule keeps slipping. Does it have enough practice material?" },
    {
      from: "agent",
      text: "Only two problems so far. I found six more in Lecture 07 and added them to Chain rule, so your next review has fresh ones.",
    },
  ],
};

/** Lesson openings written out for the prototype; other ideas get a placeholder. */
export const LESSON_TEXT: Record<string, { paragraphs: string[]; question: string }> = {
  "Gradient descent": {
    paragraphs: [
      "You already know the gradient points in the direction where the loss rises fastest.",
      "So if we want the loss to go down, the obvious move is to step the other way: take the current weights and subtract a small multiple of the gradient. Repeat, and the weights slide downhill on the loss surface.",
    ],
    question: "Why do we subtract the gradient instead of adding it? Explain it in your own words.",
  },
};

export function projectById(id: string): Project {
  const project = PROJECTS.find((candidate) => candidate.id === id);
  if (!project) throw new Error(`Unknown project: ${id}`);
  return project;
}
