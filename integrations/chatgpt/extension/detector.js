// A missing stop control means only that generation ended, not that a task succeeded.
// No textContent, input values, conversation URLs, or page internals are inspected.
(function (root) {
  class Detector {
    constructor() { this.reset(); }
    reset() { this.active = false; this.absentAt = null; }
    sample(busy, now) {
      if (busy) {
        this.absentAt = null;
        if (!this.active) { this.active = true; return "working"; }
      } else if (this.active) {
        this.absentAt ??= now;
        if (now - this.absentAt >= 2000) {
          this.reset();
          return "ended";
        }
      }
      return null;
    }
  }
  root.PebblyDetector = Detector;
  if (typeof module !== "undefined") module.exports = Detector;
})(globalThis);
