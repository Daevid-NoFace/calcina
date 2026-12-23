//! The worked example shown on a first visit without a project link.

import file from '../../docs/examples/reinforced-120.json?raw'

/** The example's project text without the file's report identity and language, so neither the
 * example's author nor its English reaches the visitor's report. */
export function exampleProject(): string {
  const project = JSON.parse(file)
  delete project.report.identity
  delete project.report.language
  return JSON.stringify(project)
}
