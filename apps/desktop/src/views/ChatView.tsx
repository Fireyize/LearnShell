import { Chat } from "../components/Chat";
import { CHAT } from "../data/sample";

/** The general chat: one agent that can reach every project and change the app. */
export function ChatView() {
  return <Chat initial={CHAT} placeholder="Ask anything, or tell it what to set up" />;
}
