// ペイン・エディタを閉じる前の確認（未保存の編集・実行中のプロセス）。ワークスペースとプロジェクトのエディタで使う。
import { Button, Modal } from "../../shared/ui";
import { useWorkspace } from "./store";
import { tr } from "../../shared/i18n";

export function CloseConfirmHost() {
  const confirm = useWorkspace((s) => s.confirm);
  const setConfirm = useWorkspace((s) => s.setConfirm);
  if (!confirm) return null;
  return (
    <Modal
      title={confirm.title}
      onClose={() => setConfirm(null)}
      footer={
        <>
          <Button onClick={() => setConfirm(null)}>{tr("キャンセル", "Cancel")}</Button>
          <Button
            variant="danger"
            onClick={() => {
              const c = confirm;
              setConfirm(null);
              c.onConfirm();
            }}
          >
            {confirm.confirmLabel}
          </Button>
        </>
      }
    >
      <p>{confirm.message}</p>
      <ul>
        {confirm.items.map((x) => (
          <li key={x}>{x}</li>
        ))}
      </ul>
    </Modal>
  );
}
