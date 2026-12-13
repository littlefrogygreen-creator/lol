import { Component, ComponentProps } from "solid-js";
import { JSX } from "solid-js/jsx-runtime";
import { Dynamic } from "solid-js/web";
import { cn } from "../../utils/style";

type BadgeElement = "a" | "button" | "div" | "span";
type Props<T extends BadgeElement = BadgeElement> = {
    children: JSX.Element;
    theme: "primary" | "secondary";
    as?: T;
} & ComponentProps<T>;

export const Badge: Component<Props> = (props) => {
    const themeClass = () =>
        ({
            secondary: "bg-neutral-800 text-neutral-100 border border-neutral-600",
            primary: "bg-[#0a8e9e] text-white font-bold border border-[#6ff0e4]",
        })[props.theme];

    return (
        <Dynamic
            {...props}
            component={props.as ?? "span"}
            class={cn(
                "uppercase inline-flex justify-center items-center rounded-full px-3 py-0.5 text-md",
                themeClass(),
                props.class,
            )}
        >
            {props.children}
        </Dynamic>
    );
};
