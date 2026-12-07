// Mounts a component in the test's document and unmounts it after the test.
import { createRawSnippet, flushSync, mount, unmount, type Component, type ComponentProps, type Snippet } from "svelte";
import { afterEach } from "vitest";

const mounted: Record<string, unknown>[] = [];

afterEach(() => {
  for (const component of mounted.splice(0)) {
    void unmount(component);
  }
  document.body.innerHTML = "";
});

/** Mounts `component` with `props` and returns the element it renders into. */
// Any component: `ComponentProps` checks the props against it.
export function render<C extends Component<any>>(component: C, props: ComponentProps<C>): HTMLElement {
  const target = document.createElement("div");
  document.body.append(target);
  mounted.push(mount(component, { target, props }));
  flushSync();
  return target;
}

/** A snippet that renders `text` in a `<span>`. */
export function text(value: string): Snippet {
  return createRawSnippet(() => ({ render: () => `<span>${value}</span>` }));
}

/** The element matching `selector` under `root`, or a failed test. */
export function find<E extends Element = HTMLElement>(root: ParentNode, selector: string): E {
  const element = root.querySelector<E>(selector);
  if (!element) {
    throw new Error(`nothing matches ${selector}`);
  }
  return element;
}
