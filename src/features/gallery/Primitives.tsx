import { Avatar } from "../../ui/Avatar";
import { IconTile } from "../../ui/IconTile";
import { CodeText } from "../../ui/CodeText";
import { BrandMark } from "../../ui/BrandMark";
import { Count } from "../../ui/Count";
import { Divider } from "../../ui/Divider";
import { Icon, ICON_NAMES, type IconName } from "../../ui/Icon";
import { Kbd } from "../../ui/Kbd";
import { Stack } from "../../ui/Stack";
import { Surface } from "../../ui/Surface";
import { Tag } from "../../ui/Tag";
import { Text } from "../../ui/Text";

// The display primitives where page 3:3 draws them, at its page coordinates.

/** Figma node and page position of each icon (3:93 … 48:4307). */
const ICONS: Record<IconName, [string, number, number]> = {
  inbox: ["3:93", 200, 200], search: ["3:97", 300, 200], archive: ["3:101", 400, 200], trash: ["3:106", 500, 200], pencil: ["3:113", 600, 200],
  "chevron-down": ["3:117", 700, 200], "chevron-left": ["3:120", 800, 200], "chevron-right": ["3:123", 900, 200], star: ["3:126", 1000, 200],
  clock: ["3:129", 1100, 200], send: ["3:133", 200, 300], folder: ["3:137", 300, 300], dots: ["3:140", 400, 300], paperclip: ["3:145", 500, 300],
  settings: ["3:148", 600, 300], x: ["3:152", 700, 300], plus: ["3:156", 800, 300], check: ["3:160", 900, 300], wand: ["3:163", 1000, 300],
  sparkles: ["3:169", 1100, 300], "shield-check": ["3:172", 200, 400], "arrows-maximize": ["3:176", 300, 400], "arrow-left": ["3:186", 400, 400],
  copy: ["3:191", 500, 400], mail: ["3:195", 600, 400], bell: ["35:3446", 700, 400], palette: ["35:3452", 800, 400], filter: ["35:3455", 900, 400],
  database: ["35:3460", 1000, 400], "info-circle": ["35:3465", 1100, 400], "wifi-off": ["35:3472", 1200, 400], menu: ["45:4124", 1300, 400],
  flag: ["48:4307", 1400, 400],
};

export function Primitives() {
  return (
    <>
      {ICON_NAMES.map((name) => (
        <div key={name} className="absolute" style={{ left: ICONS[name][1], top: ICONS[name][2] }}>
          <Icon name={name} node={ICONS[name][0]} />
        </div>
      ))}
      <div className="absolute left-[1300px] top-[200px]">
        <BrandMark node="3:199" />
      </div>
      <div className="absolute left-[200px] top-[600px]">
        <Avatar initials="LM" node="5:129" textNode="5:130" />
      </div>
      {/* Parts the page draws only inside screens: shown here in every state, below the page's own content. */}
      <div className="absolute left-[200px] top-[2700px] w-[1200px]">
        <Stack gap={4}>
          <Text variant="heading">Tags, counts and keys</Text>
          <Stack direction="row" gap={2} align="center">
            {(["neutral", "brand", "ai", "success", "warning", "danger", "surface"] as const).map((tone) => (
              <Tag key={tone} tone={tone}>
                {tone}
              </Tag>
            ))}
            <Count value={12} />
            <IconTile icon="check" />
            <CodeText>{"Return-Path: <lena@northstar.example>"}</CodeText>
            <Kbd keys={["/"]} />
            <Kbd keys={["Ctrl", "Enter"]} />
          </Stack>
          <Divider />
          <Stack direction="row" gap={2}>
            {(["canvas", "surface", "subtle"] as const).map((tone) => (
              <div key={tone} className="h-12 w-40">
                <Surface tone={tone} line="right" label={tone}>
                  <Text variant="small" tone="secondary">{tone}</Text>
                </Surface>
              </div>
            ))}
          </Stack>
          <Stack direction="row" gap={2} align="center">
            <Avatar initials="LM" size={24} tone="soft" />
            <Avatar initials="LM" size={32} />
            <Avatar initials="LM" size={36} />
            <BrandMark size={28} />
            <BrandMark size={64} />
          </Stack>
        </Stack>
      </div>
    </>
  );
}
