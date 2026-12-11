import { BrandMark } from "../../ui/BrandMark";
import { Display } from "../../ui/Display";
import { Icon, type IconName } from "../../ui/Icon";
import { Text } from "../../ui/Text";

const BENEFITS: [IconName, string, string, string][] = [
  ["inbox", "One familiar inbox", "Keep work and personal mail together.", "14:1821"],
  ["sparkles", "AI where it helps", "Summarize, write and find answers.", "14:1829"],
  ["shield-check", "Your choices come first", "Choose what your assistant can use.", "14:1836"],
];

/** The welcome half of account set-up (Figma 14:1806): the mark, the name, the promise, three benefits. */
export function Welcome({ nodes }: { nodes?: boolean }) {
  const n = (id: string) => (nodes ? id : undefined);
  return (
    <>
      <BrandMark size={64} node={n("14:1807")} />
      <Display size={44} node={n("14:1817")}>HankoMail</Display>
      <Display size={36} node={n("14:1818")}>{"Your mail.\nA little more calm."}</Display>
      <div className="w-[400px] max-w-full">
        <Text variant="body" tone="secondary" as="p" node={n("14:1819")}>
          All your accounts in one place, with a little help when you need it.
        </Text>
      </div>
      <ul data-node={n("14:1820")} className="flex flex-col gap-6 pt-5">
        {BENEFITS.map(([icon, title, text, id]) => (
          <li key={id} data-node={n(id)} className="flex h-11 items-center gap-4">
            <Icon name={icon} size={24} tone="brand" />
            <span className="flex flex-col gap-1">
              <Text variant="strong">{title}</Text>
              <Text tone="secondary">{text}</Text>
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}
