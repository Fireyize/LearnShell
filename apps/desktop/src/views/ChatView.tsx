import { Chat } from "../components/Chat";

/** The general chat: one agent that can reach every project. */
export function ChatView() {
  return <Chat project={null} placeholder="Ask anything" />;
}
