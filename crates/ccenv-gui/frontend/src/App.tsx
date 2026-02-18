import { BrowserRouter, Routes, Route, Navigate } from "react-router-dom";
import { EnvironmentProvider } from "./contexts/EnvironmentContext";
import { ToastProvider } from "./components/ui/Toast";
import Sidebar from "./components/layout/Sidebar";
import Header from "./components/layout/Header";
import Dashboard from "./pages/Dashboard";
import Environments from "./pages/Environments";
import Plugins from "./pages/Plugins";
import Backup from "./pages/Backup";
import Templates from "./pages/Templates";
import Doctor from "./pages/Doctor";
import Diff from "./pages/Diff";
import EnvironmentDetail from "./pages/EnvironmentDetail";

function App() {
  return (
    <BrowserRouter>
      <ToastProvider>
        <EnvironmentProvider>
          <div className="flex h-screen w-screen overflow-hidden">
            <Sidebar />
            <div className="flex-1 flex flex-col overflow-hidden">
              <Header />
              <main className="flex-1 overflow-y-auto p-6">
                <Routes>
                  <Route path="/" element={<Navigate to="/dashboard" replace />} />
                  <Route path="/dashboard" element={<Dashboard />} />
                  <Route path="/environments" element={<Environments />} />
                  <Route path="/environments/:envName" element={<EnvironmentDetail />} />
                  <Route path="/plugins" element={<Plugins />} />
                  <Route path="/backup" element={<Backup />} />
                  <Route path="/templates" element={<Templates />} />
                  <Route path="/doctor" element={<Doctor />} />
                  <Route path="/diff" element={<Diff />} />
                </Routes>
              </main>
            </div>
          </div>
        </EnvironmentProvider>
      </ToastProvider>
    </BrowserRouter>
  );
}

export default App;
