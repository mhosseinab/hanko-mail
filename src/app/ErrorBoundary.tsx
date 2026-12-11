import { Component, type ReactNode } from "react";
import { EmptyState } from "../patterns/EmptyState";

/**
 * Catches an error while drawing part of the window, so that part shows a
 * message instead of the whole window going blank.
 */
export class ErrorBoundary extends Component<{ what: string; resetKey?: unknown; children: ReactNode }, { error: string | null }> {
  state = { error: null as string | null };

  static getDerivedStateFromError(error: unknown) {
    return { error: error instanceof Error ? error.message : String(error) };
  }

  componentDidCatch(error: unknown) {
    console.error(`${this.props.what} failed to draw`, error);
  }

  // Showing something else (another message, another folder) gives it a fresh try.
  componentDidUpdate(previous: { resetKey?: unknown }) {
    if (this.state.error !== null && previous.resetKey !== this.props.resetKey) this.setState({ error: null });
  }

  render() {
    if (this.state.error === null) return this.props.children;
    return (
      <div className="flex size-full items-center justify-center p-8">
        <div className="h-[340px] w-[389px] max-w-full">
          <EmptyState tag="Something went wrong" icon="info-circle" tone="warning" title={`${this.props.what} could not be shown`} text={this.state.error} action={{ label: "Try again", onClick: () => this.setState({ error: null }) }} />
        </div>
      </div>
    );
  }
}
