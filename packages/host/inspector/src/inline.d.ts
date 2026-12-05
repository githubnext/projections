// Vite's `?inline` asset imports: the file as a data URL.
declare module '*?inline' {
  const url: string
  export default url
}
