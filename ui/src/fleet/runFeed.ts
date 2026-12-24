// A past run's messages, for the strip's Feed while that run's review is shown (D-307).

import { useEffect, useState } from "react";
import { runEvents } from "./api";
import { isCommand, isMessage, type CommandEvent, type MessageEvent } from "./types";

export function useRunMessages(run: string | null): { messages: MessageEvent[]; commands: CommandEvent[] } {
  const [feed, setFeed] = useState<{ messages: MessageEvent[]; commands: CommandEvent[] }>({ messages: [], commands: [] });
  useEffect(() => {
    setFeed({ messages: [], commands: [] });
    if (!run) return;
    let live = true;
    runEvents(run).then(
      (events) => live && setFeed({ messages: events.filter(isMessage).reverse(), commands: events.filter(isCommand).reverse() }),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [run]);
  return feed;
}
