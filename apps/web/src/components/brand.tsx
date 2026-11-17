// The shared green A mark; adjacent wordmarks provide the accessible name.
export function BrandMark() {
  return (
    <img
      className="brand-mark"
      src="/azums-mark.svg"
      width={31}
      height={31}
      alt=""
      aria-hidden="true"
    />
  );
}
