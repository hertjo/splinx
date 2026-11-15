/** The Splinx mark and name, for the navigation bar. */
export function Brand() {
  return (
    <span className="inline-flex items-center gap-2.5">
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src="/splinx-mark.png" alt="" width={26} height={26} className="rounded-[7px]" />
      <span className="text-[15px] font-semibold tracking-tight">Splinx</span>
      <span className="text-[11px] font-medium uppercase tracking-[0.12em] text-fd-muted-foreground">Docs</span>
    </span>
  );
}
