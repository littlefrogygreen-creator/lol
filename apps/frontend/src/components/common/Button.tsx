import { VariantProps, cva } from "class-variance-authority";
import { JSX, splitProps } from "solid-js";
import { cn } from "../../utils/style";

export const buttonVariants = cva(
    "uppercase inline-flex items-center font-medium rounded-xl transition ease-in-out duration-150",
    {
        variants: {
            variant: {
                primary:
                    "bg-linear-to-b from-[#f7e7b8] via-[#dcbb74] to-[#b58d42] text-[#2a1d06] border-2 border-[#5c4316] shadow-[inset_0_2px_0_rgba(255,255,255,.5),0_3px_0_#4a3510] hover:brightness-110 active:translate-y-0.5",
                secondary:
                    "text-neutral-300 border border-neutral-700 bg-primary hover:bg-neutral-800",
                transparent: "hover:bg-white/10 disabled:pointer-events-none",
            },
            size: {
                default: "px-4 py-1 text-xl",
            },
        },
        defaultVariants: {
            variant: "primary",
            size: "default",
        },
    },
);

type Props = JSX.HTMLAttributes<HTMLButtonElement> &
    VariantProps<typeof buttonVariants>;

export function Button(props: Props) {
    const [local, other] = splitProps(props, ["children", "variant", "size"]);

    return (
        <button {...other} class={cn(buttonVariants(local), props.class)}>
            {local.children}
        </button>
    );
}
