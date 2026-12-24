import { Component, type ReactNode } from "react";

/** Keeps the rest of the window working when one part of it cannot be drawn. A new `resetKey` tries again. */
export class ErrorBoundary extends Component<
  { fallback: ReactNode; children: ReactNode; resetKey?: unknown },
  { failed: boolean }
> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidUpdate(prev: { resetKey?: unknown }) {
    if (this.state.failed && prev.resetKey !== this.props.resetKey) this.setState({ failed: false });
  }

  render() {
    return this.state.failed ? this.props.fallback : this.props.children;
  }
}
