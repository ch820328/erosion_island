/** Dev proxy：轉發 /api、/ws 到 Rust 後端。BACK_PORT 由 run.sh 注入。 */
const backPort = process.env.BACK_PORT || '20889';
const target = `http://127.0.0.1:${backPort}`;

const TRANSIENT = new Set(['EPIPE', 'ECONNRESET']);

function isTransient(err) {
  return err && TRANSIENT.has(err.code);
}

/**
 * 後端重啟時 Vite 會刷 ws proxy EPIPE；在 Vite 掛載 listener 前包一層過濾。
 */
function silenceTransientProxyErrors(proxy) {
  const on = proxy.on.bind(proxy);
  proxy.on = function (event, listener) {
    if (event === 'error') {
      return on(event, (err, req, res) => {
        if (isTransient(err)) {
          if (res && typeof res.end === 'function') {
            try {
              res.end();
            } catch {
              /* ignore */
            }
          }
          return;
        }
        listener(err, req, res);
      });
    }
    if (event === 'proxyReqWs') {
      return on(event, (proxyReq, req, socket, options) => {
        listener(proxyReq, req, socket, options);
        for (const handler of socket.listeners('error')) {
          socket.removeListener('error', handler);
          socket.on('error', (err) => {
            if (isTransient(err)) return;
            handler(err);
          });
        }
      });
    }
    return on(event, listener);
  };
}

module.exports = {
  '/api': {
    target,
    secure: false,
    changeOrigin: true,
    configure: silenceTransientProxyErrors,
  },
  '/ws': {
    target,
    secure: false,
    ws: true,
    changeOrigin: true,
    configure: silenceTransientProxyErrors,
  },
};
