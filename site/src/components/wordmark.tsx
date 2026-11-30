export function Wordmark({ className, label }: { className?: string; label?: string }) {
  return (
    <svg
      className={className}
      viewBox="0 0 280 64"
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
    >
      <text
        x="140"
        y="55"
        textAnchor="middle"
        fill="currentColor"
        fontFamily="var(--sans)"
        fontSize="96"
        fontWeight="700"
        letterSpacing="-0.035em"
      >
        woven
      </text>
    </svg>
  );
}
