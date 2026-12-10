import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import "../i18n";
import { useStudio } from "../state/store";
import { Problems } from "./Problems";

// Regression: before the first analysis arrives, the selector must return a
// stable value. A fresh `[]` on every read made React 19 re-render forever
// (error #185), which left the desktop window blank at startup.
test("renders without an analysis", () => {
  useStudio.setState({ analysis: null });
  render(<Problems />);
  expect(screen.getByText(/./)).toBeTruthy();
});
