// The order Hunks goes over a change's files in: the source first, then its
// tests, then the docs, each as the diff has them. Told from the path alone,
// by the names tests and docs commonly have.

export type Kind = "source" | "tests" | "docs";

/** A folder tests are kept in, or what they read. */
const TEST_FOLDER = /(^|\/)(tests?|__tests__|__mocks__|__snapshots__|specs?|e2e|testdata|fixtures)\//i;
/** `login.test.ts`, `login_test.go`, `deploy-test.sh`, `login_spec.rb`; `test_login.py`; `tests.rs`, `conftest.py`; `LoginTest.java`, `LoginTests.cs`. */
const TEST_FILE = [/[._-](tests?|spec)\.[^/]+$/i, /(^|\/)test_[^/]+$/i, /(^|\/)(tests?|conftest)\.[^/.]+$/i, /[a-z0-9](Tests?|Spec)\.[^/.]+$/];
const DOCS = [/(^|\/)docs?\//i, /\.(md|mdx|markdown|rst|adoc)$/i, /(^|\/)(readme|changelog|license|licence|notice|authors|contributing)(\.txt)?$/i];

export function kindOf(path: string): Kind {
  if (TEST_FOLDER.test(path) || TEST_FILE.some((t) => t.test(path))) return "tests";
  return DOCS.some((d) => d.test(path)) ? "docs" : "source";
}

const ORDER: Kind[] = ["source", "tests", "docs"];

/** The places of `paths`, in the order to read them. */
export const readingOrder = (paths: string[]): number[] => ORDER.flatMap((kind) => paths.flatMap((path, at) => (kindOf(path) === kind ? [at] : [])));
