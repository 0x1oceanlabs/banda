/** The worker that reads PDFs off the main thread: PDF.js's, loaded
 * through a file of Banda's so Vite bundles it as a module worker, as the
 * Diff's is, and tests never run it. Its build for older browsers, as
 * the page's is: the other loads in no Safari before 18.4 (#5545). */
import "./pdf-fills"
import "pdfjs-dist/legacy/build/pdf.worker.min.mjs"
