'use client';

import { useEffect, useState } from 'react';
import { TrendingUp, AlertTriangle, Activity, DollarSign, Target, Award } from 'lucide-react';
import useSWR from 'swr';

const fetcher = (url: string) => fetch(url).then(res => res.json());

interface Metrics {
  total_trades: number;
  winning_trades: number;
  losing_trades: number;
  failed_trades: number;
  win_rate: number;
  total_profit: number;
  total_loss: number;
  net_pnl: number;
}

interface Position {
  id: string;
  token_address: string;
  symbol: string;
  entry_price: number;
  current_price: number;
  amount: number;
  entry_time: number;
  pnl_percent: number;
  tx_hash: string;
}

export default function Home() {
  const [apiUrl, setApiUrl] = useState('http://localhost:3001');

  const { data: metrics, error: metricsError } = useSWR<Metrics>(`${apiUrl}/metrics`, fetcher, {
    refreshInterval: 2000,
  });

  const { data: positions, error: positionsError } = useSWR<Position[]>(`${apiUrl}/positions`, fetcher, {
    refreshInterval: 2000,
  });

  return (
    <main className="min-h-screen bg-gradient-to-br from-gray-900 via-purple-900 to-black p-8">
      <div className="max-w-7xl mx-auto">
        <header className="mb-12">
          <h1 className="text-5xl font-bold text-transparent bg-clip-text bg-gradient-to-r from-purple-400 to-pink-600 mb-2">
            🚀 Memecoin Trading Bot
          </h1>
          <p className="text-gray-400 text-lg">Advanced gem detection & rug pull protection</p>
        </header>

        {/* Metrics Grid */}
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6 mb-12">
          <MetricCard
            icon={<Activity className="w-8 h-8" />}
            title="Total Trades"
            value={metrics?.total_trades || 0}
            color="blue"
          />
          <MetricCard
            icon={<Award className="w-8 h-8" />}
            title="Win Rate"
            value={`${(metrics?.win_rate || 0).toFixed(1)}%`}
            color="green"
          />
          <MetricCard
            icon={<DollarSign className="w-8 h-8" />}
            title="Net PnL"
            value={`${(metrics?.net_pnl || 0).toFixed(2)}%`}
            color={metrics && metrics.net_pnl >= 0 ? "green" : "red"}
          />
          <MetricCard
            icon={<TrendingUp className="w-8 h-8" />}
            title="Winning Trades"
            value={metrics?.winning_trades || 0}
            color="green"
          />
          <MetricCard
            icon={<AlertTriangle className="w-8 h-8" />}
            title="Losing Trades"
            value={metrics?.losing_trades || 0}
            color="red"
          />
          <MetricCard
            icon={<Target className="w-8 h-8" />}
            title="Total Profit"
            value={`${(metrics?.total_profit || 0).toFixed(2)}%`}
            color="green"
          />
        </div>

        {/* Active Positions */}
        <div className="bg-gray-800 bg-opacity-50 backdrop-blur-lg rounded-2xl p-8 shadow-2xl">
          <h2 className="text-3xl font-bold mb-6 text-white flex items-center gap-3">
            <Activity className="w-8 h-8 text-purple-400" />
            Active Positions
          </h2>

          {positions && positions.length > 0 ? (
            <div className="overflow-x-auto">
              <table className="w-full">
                <thead>
                  <tr className="border-b border-gray-700">
                    <th className="text-left py-3 px-4 text-gray-400 font-semibold">Symbol</th>
                    <th className="text-left py-3 px-4 text-gray-400 font-semibold">Entry Price</th>
                    <th className="text-left py-3 px-4 text-gray-400 font-semibold">Current Price</th>
                    <th className="text-left py-3 px-4 text-gray-400 font-semibold">Amount</th>
                    <th className="text-left py-3 px-4 text-gray-400 font-semibold">PnL</th>
                    <th className="text-left py-3 px-4 text-gray-400 font-semibold">Age</th>
                  </tr>
                </thead>
                <tbody>
                  {positions.map((position) => (
                    <tr key={position.id} className="border-b border-gray-700 hover:bg-gray-700 transition-colors">
                      <td className="py-4 px-4">
                        <div className="font-bold text-white">{position.symbol}</div>
                        <div className="text-xs text-gray-400">{position.token_address.slice(0, 10)}...</div>
                      </td>
                      <td className="py-4 px-4 text-gray-300">{position.entry_price.toFixed(8)}</td>
                      <td className="py-4 px-4 text-gray-300">{position.current_price.toFixed(8)}</td>
                      <td className="py-4 px-4 text-gray-300">{position.amount.toFixed(4)} ETH</td>
                      <td className="py-4 px-4">
                        <span className={`font-bold ${position.pnl_percent >= 0 ? 'text-green-400' : 'text-red-400'}`}>
                          {position.pnl_percent >= 0 ? '+' : ''}{position.pnl_percent.toFixed(2)}%
                        </span>
                      </td>
                      <td className="py-4 px-4 text-gray-300">
                        {Math.floor((Date.now() / 1000 - position.entry_time) / 60)}m
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : (
            <div className="text-center py-12">
              <p className="text-gray-400 text-lg">No active positions</p>
              <p className="text-gray-500 text-sm mt-2">The bot is scanning for gems...</p>
            </div>
          )}
        </div>

        {/* Status Footer */}
        <div className="mt-8 text-center">
          <div className="inline-flex items-center gap-2 bg-green-500 bg-opacity-20 text-green-400 px-4 py-2 rounded-full">
            <div className="w-2 h-2 bg-green-400 rounded-full animate-pulse"></div>
            Bot Active - Scanning for opportunities
          </div>
        </div>
      </div>
    </main>
  );
}

function MetricCard({ icon, title, value, color }: { icon: React.ReactNode; title: string; value: string | number; color: string }) {
  const colorClasses = {
    blue: 'from-blue-500 to-blue-700',
    green: 'from-green-500 to-green-700',
    red: 'from-red-500 to-red-700',
    purple: 'from-purple-500 to-purple-700',
  };

  return (
    <div className="bg-gray-800 bg-opacity-50 backdrop-blur-lg rounded-2xl p-6 shadow-xl hover:shadow-2xl transition-shadow">
      <div className={`inline-flex p-3 rounded-xl bg-gradient-to-br ${colorClasses[color as keyof typeof colorClasses]} mb-4`}>
        {icon}
      </div>
      <h3 className="text-gray-400 text-sm font-semibold mb-2">{title}</h3>
      <p className="text-3xl font-bold text-white">{value}</p>
    </div>
  );
}
