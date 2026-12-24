// Vite's `?raw` imports: a file's text (the format doc's examples in tests).
declare module "*?raw" {
  const text: string;
  export default text;
}
