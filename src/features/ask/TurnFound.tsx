import { useState } from "react";
import { useApp } from "../../state";
import type { AiFound, SearchPlan } from "../../types";
import { Button } from "../../ui/Button";
import { SourceList } from "../../ui/SourceList";
import { Text } from "../../ui/Text";
import { messageRow } from "../ai/found";

const FIRST = 5;

/** A question the search alone answers: how many messages there are, or which. */
export function TurnFound({ found, operation }: { found: AiFound; operation: SearchPlan["operation"] }) {
  const { narrow, selectMessage } = useApp();
  const [all, setAll] = useState(false);
  if (operation === "count")
    return (
      <p className="m-0 flex items-baseline gap-2">
        <Text variant="title">{found.total.toLocaleString("en-US")}</Text>
        <Text variant="body">{found.total === 1 ? "message matches" : "messages match"}</Text>
      </p>
    );
  const some = operation === "latest" ? found.messages.slice(0, 1) : all ? found.messages : found.messages.slice(0, FIRST);
  const more = operation === "latest" ? 0 : found.messages.length - some.length;
  return (
    <>
      {some.length > 0 && <SourceList label="Messages" items={some.map((m) => messageRow(m, (id) => void selectMessage(id)))} />}
      {more > 0 && <div className="flex"><Button variant="subtle" size={narrow ? 44 : 32} onClick={() => setAll(true)}>{`Show ${more} more`}</Button></div>}
      {all && found.total > found.messages.length && <Text variant="small" tone="secondary" as="p">{`The first ${found.messages.length} are shown. Open it as a search to see the rest.`}</Text>}
    </>
  );
}
