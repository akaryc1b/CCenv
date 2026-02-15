import { ButtonHTMLAttributes, ReactNode } from "react";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "default" | "primary" | "danger";
  size?: "sm" | "md";
  children: ReactNode;
}

export default function Button({
  variant = "default",
  size = "md",
  children,
  className = "",
  disabled,
  ...props
}: ButtonProps) {
  const variantClass =
    variant === "primary"
      ? "glass-button-primary"
      : variant === "danger"
        ? "glass-button-danger"
        : "";

  const sizeClass = size === "sm" ? "text-xs px-3 py-1.5" : "";

  return (
    <button
      className={`glass-button ${variantClass} ${sizeClass} ${disabled ? "opacity-50 cursor-not-allowed" : ""} ${className}`}
      disabled={disabled}
      {...props}
    >
      {children}
    </button>
  );
}
