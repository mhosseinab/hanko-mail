import logo from "../assets/hankomail-logo.svg";

/** The HankoMail mark ("Brand/HankoMail"). */
export function BrandMark({ size = 36 }: { size?: 28 | 36 | 64 }) {
  return <img src={logo} width={size} height={size} alt="" className="block shrink-0" />;
}
