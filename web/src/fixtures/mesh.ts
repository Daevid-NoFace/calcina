import type { Mesh } from '../field'

/** Test helper: the nx x ny rectangle mesh of `Mesh::rectangle` (node id j*(nx+1)+i, cells [n0,n1,n3],[n0,n3,n2]). */
export function rectMesh(nx: number, ny: number, b: number, h: number): Mesh {
  const nodes: number[] = []
  for (let j = 0; j <= ny; j++) for (let i = 0; i <= nx; i++) nodes.push((i * b) / nx, (j * h) / ny)
  const triangles: number[] = []
  for (let j = 0; j < ny; j++)
    for (let i = 0; i < nx; i++) {
      const n0 = j * (nx + 1) + i
      const n1 = n0 + 1
      const n2 = n0 + nx + 1
      triangles.push(n0, n1, n2 + 1, n0, n2 + 1, n2)
    }
  return { nodes: Float64Array.from(nodes), triangles: Uint32Array.from(triangles) }
}
