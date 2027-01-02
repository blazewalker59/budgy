/** Budgy's ring, as on its icon: the ground it's on is the icon's. */
export function Mark({
  size = 22,
  className,
}: {
  size?: number
  className?: string
}) {
  return (
    <svg
      aria-hidden
      width={size}
      height={size}
      viewBox="0 0 48 48"
      fill="none"
      strokeWidth={7}
      strokeLinecap="round"
      className={className}
    >
      <g transform="rotate(-90 24 24)">
        <circle
          cx="24"
          cy="24"
          r="19.5"
          className="stroke-foreground"
          strokeDasharray="80.3 122.6"
        />
        <circle
          cx="24"
          cy="24"
          r="19.5"
          className="stroke-accent"
          strokeDasharray="25.2 122.6"
          strokeDashoffset="-89.5"
        />
      </g>
    </svg>
  )
}
