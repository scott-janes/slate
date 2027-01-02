import { describe, expect, it } from "vitest";
import { kindOf, readingOrder } from "./order";

describe("the order of Hunks", () => {
  it.each([
    "src/app/login.test.ts",
    "ui/Login.spec.tsx",
    "server/login_test.go",
    "app/models/login_spec.rb",
    "app/test_login.py",
    "app/conftest.py",
    "core/src/diff/tests.rs",
    "core/tests/support/mod.rs",
    "src/test/java/app/Login.java",
    "src/LoginTest.java",
    "Auth/LoginTests.cs",
    "scripts/deploy-test.sh",
    "web/__tests__/login.js",
    "web/__snapshots__/login.js.snap",
    "parser/testdata/one.md",
    "tests/fixtures/README.md",
  ])("%s is a test", (path) => expect(kindOf(path)).toBe("tests"));

  it.each(["README.md", "docs/architecture.md", "docs/images/board.png", "guide/index.rst", "LICENSE", "CHANGELOG", "doc/api.adoc", "docs/testing.md"])("%s is docs", (path) =>
    expect(kindOf(path)).toBe("docs"),
  );

  it.each(["src/latest.ts", "src/contest.rs", "src/inspect.go", "src/attestation/key.py", "requirements.txt", "CMakeLists.txt", "src/doctor.rs", "Makefile", "src/testing.rs"])(
    "%s is source",
    (path) => expect(kindOf(path)).toBe("source"),
  );

  it("is source, tests, docs, each as the diff has them", () => {
    const paths = ["README.md", "src/b.test.ts", "src/b.ts", "docs/a.md", "src/a.ts", "tests/a.rs"];
    expect(readingOrder(paths).map((at) => paths[at])).toEqual(["src/b.ts", "src/a.ts", "src/b.test.ts", "tests/a.rs", "README.md", "docs/a.md"]);
    expect(readingOrder([])).toEqual([]);
  });
});
