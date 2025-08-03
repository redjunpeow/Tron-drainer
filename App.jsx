import React, { useEffect, useState } from "react";

function App() {
  const [balance, setBalance] = useState(0);
  const [logs, setLogs] = useState([]);
  const [target, setTarget] = useState("");
  const [input, setInput] = useState("");
  const [myAddress, setMyAddress] = useState("");

  useEffect(() => {
    const fetchAll = () => {
      fetch("/balance").then(res => res.json()).then(setBalance);
      fetch("/logs").then(res => res.json()).then(setLogs);
      fetch("/my_address").then(res => res.json()).then(setMyAddress);
    };
    fetchAll();
    const interval = setInterval(fetchAll, 3000);
    return () => clearInterval(interval);
  }, []);

  const handleSetTarget = (e) => {
    e.preventDefault();
    fetch("/set_target", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ target_address: input }),
    }).then(() => {
      setTarget(input);
      setInput("");
      alert("출금 주소가 변경되었습니다.");
    });
  };

  const handleDrain = () => {
    fetch("/drain", { method: "POST" })
      .then(res => res.json())
      .then(data => {
        if (data.success) {
          alert("즉시 출금 성공!\nTxID: " + data.txid);
        } else {
          alert("즉시 출금 실패 (잔액 부족 또는 오류)");
        }
      });
  };

  return (
    <div style={{ maxWidth: 600, margin: "60px auto", fontFamily: "sans-serif" }}>
      <h2>Tron 자동 출금 대시보드</h2>
      <div style={{ fontSize: 14, color: "#888", marginBottom: 8 }}>
        <b>내 Tron 주소:</b> {myAddress}
      </div>
      <form onSubmit={handleSetTarget}>
        <input
          placeholder="출금 지갑 주소"
          value={input}
          onChange={(e) => setInput(e.target.value)}
          style={{ width: "300px", fontSize: 16 }}
        />
        <button type="submit" style={{ marginLeft: 8, fontSize: 16 }}>설정</button>
      </form>
      <p style={{ marginTop: 24, fontSize: 18 }}>
        <b>현재 출금주소:</b> {target}
      </p>
      <h3>지갑 잔액: <span style={{ color: "green" }}>{balance} TRX</span></h3>
      <button onClick={handleDrain} style={{ marginBottom: 16, marginTop: 12, fontSize: 18, background: "#dc143c", color: "#fff", padding: "10px 22px", border: "none", borderRadius: 5, cursor: "pointer" }}>즉시 출금(DRAIN)</button>
      <h4>출금 내역</h4>
      <table border="1" cellPadding="6" cellSpacing="0" width="100%">
        <thead>
          <tr>
            <th>시간</th>
            <th>출금주소</th>
            <th>금액</th>
            <th>TxHash</th>
          </tr>
        </thead>
        <tbody>
          {logs.map((log, i) => (
            <tr key={i}>
              <td>{log.time}</td>
              <td>{log.to}</td>
              <td>{log.amount}</td>
              <td>{log.tx_hash}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export default App;
