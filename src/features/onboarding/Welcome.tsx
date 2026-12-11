import { BrandMark } from "../../ui/BrandMark";
import { Display } from "../../ui/Display";
import { Icon, type IconName } from "../../ui/Icon";
import { Text } from "../../ui/Text";

const BENEFITS: [IconName, string, string][] = [
  ["inbox", "One familiar inbox", "Keep work and personal mail together."],
  ["sparkles", "AI where it helps", "Summarize, write and find answers."],
  ["shield-check", "Your choices come first", "Choose what your assistant can use."],
];

/** The welcome half of account set-up: the mark, the name, the promise, three benefits. */
export function Welcome() {
  return (
    <>
      <BrandMark size={64} />
      <Display size={44}>HankoMail</Display>
      <Display size={36}>{"Your mail.\nA little more calm."}</Display>
      <div className="w-[400px] max-w-full">
        <Text variant="body" tone="secondary" as="p">
          All your accounts in one place, with a little help when you need it.
        </Text>
      </div>
      <ul className="flex flex-col gap-6 pt-5">
        {BENEFITS.map(([icon, title, text]) => (
          <li key={title} className="flex h-11 items-center gap-4">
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
