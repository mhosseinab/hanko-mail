import logo from "../assets/hankomail-logo.svg";

/** The HankoMail mark (Figma "Brand/HankoMail", 3:199). */
export function BrandMark({ size = 36, node }: { size?: 28 | 36 | 64; node?: string }) {
  return <img data-node={node} src={logo} width={size} height={size} alt="" className="block shrink-0" />;
}
