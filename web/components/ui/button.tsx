import Link from "next/link";
import { forwardRef, type ComponentPropsWithoutRef, type ReactNode } from "react";
import { ArrowRight } from "lucide-react";
import { cn } from "@/lib/cn";
import { Spinner } from "./spinner";

/*
  Buttons, cobalt design system.
  One recipe: quiet fill, 1px inset hairline ring, 11px corner, 14.5px/500 monospace.
  States speak through fill value and inversion, not colour or shadow.
    dark / blue / green   primary: ink fill, surface text (inverts with the theme; never a blue fill)
    gradient              same as dark: cobalt has no gradients
    ghost                 transparent, hover fill
    soft / white           quiet surface fill with a hairline ring
    outline-green / small-outline  transparent with a hairline ring
  Fill swaps instantly; only transform and opacity animate.
*/

export type ButtonVariant =
  | "dark"
  | "gradient"
  | "outline-green"
  | "ghost"
  | "small-outline"
  | "soft"
  | "green"
  | "white"
  | "blue";
export type ButtonSize = "xs" | "sm" | "md" | "lg" | "xl";

const base =
  "inline-flex items-center justify-center gap-[6px] whitespace-nowrap font-medium select-none rounded-[11px] transition-[transform,opacity] duration-150 active:scale-[0.98] focus-ring disabled:pointer-events-none disabled:opacity-60";

const ring = "ring-1 ring-inset ring-[var(--c-stroke)]";

const variants: Record<ButtonVariant, string> = {
  dark: "bg-ink text-white hover:opacity-85 disabled:bg-sand disabled:text-muted disabled:opacity-100",
  gradient: "bg-ink text-white hover:opacity-85 disabled:bg-sand disabled:text-muted disabled:opacity-100",
  "outline-green": `bg-transparent text-ink ${ring} hover:bg-sand active:bg-sand-dark`,
  ghost: "bg-transparent text-muted hover:bg-sand hover:text-ink active:bg-sand-dark",
  "small-outline": `bg-transparent text-ink ${ring} hover:bg-sand`,
  soft: `bg-sand text-ink ${ring} hover:bg-sand-dark`,
  green: "bg-ink text-white hover:opacity-85",
  white: `bg-sand text-ink ${ring} hover:bg-sand-dark`,
  blue: "bg-ink text-white hover:opacity-85",
};

const sizes: Record<ButtonSize, string> = {
  xs: "h-7 px-[10px] text-label-sm",
  sm: "h-8 px-[13px] text-label-md",
  md: "h-9 px-[13px] text-button",
  lg: "h-10 px-[15px] text-button",
  xl: "h-11 px-5 text-button",
};

// Fixed heights for variants that ignore the size scale.
const fixedSize: Partial<Record<ButtonVariant, string>> = {
  "small-outline": "h-7 px-[10px] text-label-sm",
  soft: "h-7 px-[10px] text-label-sm gap-1",
};

export interface ButtonOwnProps {
  variant?: ButtonVariant;
  size?: ButtonSize;
  arrow?: boolean;
  loading?: boolean;
  icon?: ReactNode;
  className?: string;
  children?: ReactNode;
}

export function buttonClass(variant: ButtonVariant = "dark", size: ButtonSize = "md", className?: string) {
  return cn(base, variants[variant], fixedSize[variant] || sizes[size], className);
}

type ButtonProps = ButtonOwnProps & Omit<ComponentPropsWithoutRef<"button">, keyof ButtonOwnProps>;

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { variant = "dark", size = "md", arrow, loading, icon, className, children, disabled, type = "button", ...rest },
  ref,
) {
  return (
    <button
      ref={ref}
      type={type}
      className={buttonClass(variant, size, className)}
      disabled={disabled || loading}
      aria-busy={loading || undefined}
      {...rest}
    >
      {icon}
      {children}
      {loading ? <Spinner className="size-4" /> : arrow ? <ArrowRight className="size-[18px]" strokeWidth={1.5} aria-hidden /> : null}
    </button>
  );
});

type ButtonLinkProps = ButtonOwnProps & { href: string } & Omit<ComponentPropsWithoutRef<"a">, keyof ButtonOwnProps | "href">;

export function ButtonLink({ variant = "dark", size = "md", arrow, icon, className, children, href, ...rest }: ButtonLinkProps) {
  return (
    <Link href={href} className={buttonClass(variant, size, className)} {...rest}>
      {icon}
      {children}
      {arrow ? <ArrowRight className="size-[18px]" strokeWidth={1.5} aria-hidden /> : null}
    </Link>
  );
}
