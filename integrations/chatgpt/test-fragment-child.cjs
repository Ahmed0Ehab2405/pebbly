// Test harness: IPC acknowledges AFTER the production parser has consumed each
// fragment synchronously. This prevents OS pipe coalescing from hiding bugs.
const { PassThrough } = require('node:stream');
const { main } = require('./host.cjs');
const input = new PassThrough();
main(input);
process.on('message', message => {
  if (message.end) input.end();
  else {
    input.write(Buffer.from(message.bytes));
    process.send({ consumed: message.bytes.length });
  }
});
